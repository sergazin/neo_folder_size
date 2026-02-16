use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use crossbeam_channel::{Receiver, Sender};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub enum ScanMessage {
    /// Intermediate size update for a path
    SizeUpdate { path: PathBuf, size: u64 },
    /// Scan completed for the directory
    ScanComplete { path: PathBuf, sizes: HashMap<PathBuf, u64> },
}

pub struct Scanner {
    pub rx: Receiver<ScanMessage>,
    cancel: Arc<AtomicBool>,
    _handle: Option<thread::JoinHandle<()>>,
}

impl Scanner {
    pub fn new(root: &Path) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_clone = cancel.clone();
        let root = root.to_path_buf();

        let handle = thread::spawn(move || {
            Self::scan_directory(&root, &tx, &cancel_clone);
        });

        Scanner {
            rx,
            cancel,
            _handle: Some(handle),
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    fn scan_directory(root: &Path, tx: &Sender<ScanMessage>, cancel: &AtomicBool) {
        let mut sizes: HashMap<PathBuf, u64> = HashMap::new();

        // Read immediate children
        let children: Vec<PathBuf> = match fs::read_dir(root) {
            Ok(rd) => rd
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .collect(),
            Err(_) => {
                let _ = tx.send(ScanMessage::ScanComplete {
                    path: root.to_path_buf(),
                    sizes,
                });
                return;
            }
        };

        for child in &children {
            if cancel.load(Ordering::Relaxed) {
                return;
            }

            let metadata = match child.symlink_metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };

            if metadata.is_symlink() {
                sizes.insert(child.clone(), 0);
                let _ = tx.send(ScanMessage::SizeUpdate {
                    path: child.clone(),
                    size: 0,
                });
                continue;
            }

            if metadata.is_file() {
                let size = metadata.len();
                sizes.insert(child.clone(), size);
                let _ = tx.send(ScanMessage::SizeUpdate {
                    path: child.clone(),
                    size,
                });
                continue;
            }

            if metadata.is_dir() {
                let mut dir_size: u64 = 0;
                for entry in WalkDir::new(child)
                    .follow_links(false)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    if entry.file_type().is_file() {
                        dir_size += entry.metadata().map(|m| m.len()).unwrap_or(0);
                    }
                }
                sizes.insert(child.clone(), dir_size);
                let _ = tx.send(ScanMessage::SizeUpdate {
                    path: child.clone(),
                    size: dir_size,
                });
            }
        }

        let _ = tx.send(ScanMessage::ScanComplete {
            path: root.to_path_buf(),
            sizes,
        });
    }
}

impl Drop for Scanner {
    fn drop(&mut self) {
        self.cancel();
    }
}
