use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;

use crossbeam_channel::{Receiver, Sender};
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq)]
pub enum ArchiveStatus {
    Pending,
    Running { progress: f64 },
    Completed { zip_path: PathBuf },
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct ArchiveTask {
    pub id: usize,
    pub source_path: PathBuf,
    pub status: ArchiveStatus,
    pub bytes_written: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone)]
pub enum ArchiveMessage {
    Progress { id: usize, bytes_written: u64, total_bytes: u64 },
    Completed { id: usize, zip_path: PathBuf },
    Failed { id: usize, error: String },
    Cancelled { id: usize },
}

pub struct ArchiveManager {
    tasks: HashMap<usize, ArchiveTask>,
    next_id: usize,
    cancels: HashMap<usize, Arc<AtomicBool>>,
    pub rx: Receiver<ArchiveMessage>,
    tx: Sender<ArchiveMessage>,
}

impl ArchiveManager {
    pub fn new() -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self {
            tasks: HashMap::new(),
            next_id: 0,
            cancels: HashMap::new(),
            rx,
            tx,
        }
    }

    pub fn start_archive(
        &mut self,
        source: &Path,
        move_to_storage: Option<&Path>,
    ) -> usize {
        let id = self.next_id;
        self.next_id += 1;

        let task = ArchiveTask {
            id,
            source_path: source.to_path_buf(),
            status: ArchiveStatus::Pending,
            bytes_written: 0,
            total_bytes: 0,
        };
        self.tasks.insert(id, task);

        let cancel = Arc::new(AtomicBool::new(false));
        self.cancels.insert(id, cancel.clone());

        let tx = self.tx.clone();
        let source = source.to_path_buf();
        let storage = move_to_storage.map(|p| p.to_path_buf());

        thread::spawn(move || {
            Self::do_archive(id, &source, storage.as_deref(), &tx, &cancel);
        });

        id
    }

    pub fn cancel_task(&mut self, id: usize) {
        if let Some(cancel) = self.cancels.get(&id) {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn process_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                ArchiveMessage::Progress { id, bytes_written, total_bytes } => {
                    if let Some(task) = self.tasks.get_mut(&id) {
                        task.bytes_written = bytes_written;
                        task.total_bytes = total_bytes;
                        let progress = if total_bytes > 0 {
                            bytes_written as f64 / total_bytes as f64
                        } else {
                            0.0
                        };
                        task.status = ArchiveStatus::Running { progress };
                    }
                }
                ArchiveMessage::Completed { id, zip_path } => {
                    if let Some(task) = self.tasks.get_mut(&id) {
                        task.status = ArchiveStatus::Completed { zip_path };
                    }
                    self.cancels.remove(&id);
                }
                ArchiveMessage::Failed { id, error } => {
                    if let Some(task) = self.tasks.get_mut(&id) {
                        task.status = ArchiveStatus::Failed(error);
                    }
                    self.cancels.remove(&id);
                }
                ArchiveMessage::Cancelled { id } => {
                    if let Some(task) = self.tasks.get_mut(&id) {
                        task.status = ArchiveStatus::Cancelled;
                    }
                    self.cancels.remove(&id);
                }
            }
        }
    }

    pub fn active_tasks(&self) -> Vec<&ArchiveTask> {
        self.tasks
            .values()
            .filter(|t| matches!(t.status, ArchiveStatus::Pending | ArchiveStatus::Running { .. }))
            .collect()
    }

    pub fn all_tasks(&self) -> Vec<&ArchiveTask> {
        let mut tasks: Vec<_> = self.tasks.values().collect();
        tasks.sort_by_key(|t| t.id);
        tasks
    }

    pub fn is_locked(&self, path: &Path) -> bool {
        self.tasks.values().any(|t| {
            t.source_path == path
                && matches!(t.status, ArchiveStatus::Pending | ArchiveStatus::Running { .. })
        })
    }

    pub fn remove_completed(&mut self) {
        self.tasks
            .retain(|_, t| matches!(t.status, ArchiveStatus::Pending | ArchiveStatus::Running { .. }));
    }

    fn do_archive(
        id: usize,
        source: &Path,
        storage: Option<&Path>,
        tx: &Sender<ArchiveMessage>,
        cancel: &AtomicBool,
    ) {
        // Calculate total bytes
        let total_bytes = Arc::new(AtomicU64::new(0));
        let meta = source.symlink_metadata();
        let is_file = meta.as_ref().map(|m| m.is_file()).unwrap_or(false);

        if is_file {
            total_bytes.store(
                meta.as_ref().map(|m| m.len()).unwrap_or(0),
                Ordering::Relaxed,
            );
        } else {
            for entry in WalkDir::new(source)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                if entry.file_type().is_file() {
                    total_bytes.fetch_add(
                        entry.metadata().map(|m| m.len()).unwrap_or(0),
                        Ordering::Relaxed,
                    );
                }
            }
        }

        let total = total_bytes.load(Ordering::Relaxed);
        let _ = tx.send(ArchiveMessage::Progress {
            id,
            bytes_written: 0,
            total_bytes: total,
        });

        // Determine zip path
        let zip_name = format!("{}.zip", source.file_name().unwrap_or_default().to_string_lossy());
        let zip_path = source.parent().unwrap_or(source).join(&zip_name);

        // Create zip
        let file = match File::create(&zip_path) {
            Ok(f) => f,
            Err(e) => {
                let _ = tx.send(ArchiveMessage::Failed {
                    id,
                    error: e.to_string(),
                });
                return;
            }
        };

        let mut zip_writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        let mut bytes_written: u64 = 0;

        if is_file {
            // Single file archive
            let name = source.file_name().unwrap_or_default().to_string_lossy().to_string();
            if let Err(e) = zip_writer.start_file(&name, options) {
                let _ = fs::remove_file(&zip_path);
                let _ = tx.send(ArchiveMessage::Failed { id, error: e.to_string() });
                return;
            }

            match File::open(source) {
                Ok(mut src_file) => {
                    let mut buf = [0u8; 8192];
                    loop {
                        if cancel.load(Ordering::Relaxed) {
                            drop(zip_writer);
                            let _ = fs::remove_file(&zip_path);
                            let _ = tx.send(ArchiveMessage::Cancelled { id });
                            return;
                        }
                        match src_file.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                if let Err(e) = zip_writer.write_all(&buf[..n]) {
                                    drop(zip_writer);
                                    let _ = fs::remove_file(&zip_path);
                                    let _ = tx.send(ArchiveMessage::Failed { id, error: e.to_string() });
                                    return;
                                }
                                bytes_written += n as u64;
                                let _ = tx.send(ArchiveMessage::Progress {
                                    id,
                                    bytes_written,
                                    total_bytes: total,
                                });
                            }
                            Err(e) => {
                                drop(zip_writer);
                                let _ = fs::remove_file(&zip_path);
                                let _ = tx.send(ArchiveMessage::Failed { id, error: e.to_string() });
                                return;
                            }
                        }
                    }
                }
                Err(e) => {
                    drop(zip_writer);
                    let _ = fs::remove_file(&zip_path);
                    let _ = tx.send(ArchiveMessage::Failed { id, error: e.to_string() });
                    return;
                }
            }
        } else {
            // Directory archive
            for entry in WalkDir::new(source)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                if cancel.load(Ordering::Relaxed) {
                    drop(zip_writer);
                    let _ = fs::remove_file(&zip_path);
                    let _ = tx.send(ArchiveMessage::Cancelled { id });
                    return;
                }

                let entry_path = entry.path();
                let relative = entry_path.strip_prefix(source.parent().unwrap_or(source)).unwrap_or(entry_path);
                let name = relative.to_string_lossy().to_string();

                if entry.file_type().is_dir() {
                    let dir_name = if name.ends_with('/') { name } else { format!("{}/", name) };
                    let _ = zip_writer.add_directory(&dir_name, options);
                } else if entry.file_type().is_file() {
                    if let Err(e) = zip_writer.start_file(&name, options) {
                        drop(zip_writer);
                        let _ = fs::remove_file(&zip_path);
                        let _ = tx.send(ArchiveMessage::Failed { id, error: e.to_string() });
                        return;
                    }

                    match File::open(entry_path) {
                        Ok(mut src_file) => {
                            let mut buf = [0u8; 8192];
                            loop {
                                if cancel.load(Ordering::Relaxed) {
                                    drop(zip_writer);
                                    let _ = fs::remove_file(&zip_path);
                                    let _ = tx.send(ArchiveMessage::Cancelled { id });
                                    return;
                                }
                                match src_file.read(&mut buf) {
                                    Ok(0) => break,
                                    Ok(n) => {
                                        if let Err(e) = zip_writer.write_all(&buf[..n]) {
                                            drop(zip_writer);
                                            let _ = fs::remove_file(&zip_path);
                                            let _ = tx.send(ArchiveMessage::Failed { id, error: e.to_string() });
                                            return;
                                        }
                                        bytes_written += n as u64;
                                        let _ = tx.send(ArchiveMessage::Progress {
                                            id,
                                            bytes_written,
                                            total_bytes: total,
                                        });
                                    }
                                    Err(_) => break,
                                }
                            }
                        }
                        Err(_) => continue,
                    }
                }
            }
        }

        if let Err(e) = zip_writer.finish() {
            let _ = fs::remove_file(&zip_path);
            let _ = tx.send(ArchiveMessage::Failed { id, error: e.to_string() });
            return;
        }

        // Move original to trash
        if let Err(e) = trash::delete(source) {
            // Zip was created but couldn't trash original - report but keep zip
            let _ = tx.send(ArchiveMessage::Failed {
                id,
                error: format!("Zip created but failed to trash original: {}", e),
            });
            return;
        }

        // Move zip to storage if requested
        let final_path = if let Some(storage_dir) = storage {
            let dest = storage_dir.join(&zip_name);
            match fs::rename(&zip_path, &dest) {
                Ok(()) => dest,
                Err(e) => {
                    let _ = tx.send(ArchiveMessage::Failed {
                        id,
                        error: format!("Zip created, original trashed, but failed to move to storage: {}", e),
                    });
                    return;
                }
            }
        } else {
            zip_path
        };

        let _ = tx.send(ArchiveMessage::Completed { id, zip_path: final_path });
    }
}
