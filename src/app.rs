use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::actions::{ArchiveManager, StorageManager};
use crate::fs::{self, EntryKind, FsEntry, Scanner};

#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    ConfirmDelete { paths: Vec<PathBuf>, total_size: u64 },
    ConfirmZip { paths: Vec<PathBuf>, to_storage: bool },
    ConfirmSymlinkArchive { path: PathBuf, to_storage: bool },
    ConfirmSingleFileArchive { path: PathBuf, to_storage: bool },
    ConfirmQuit { active_tasks: usize },
    OverwriteZip { path: PathBuf, to_storage: bool },
    Error(String),
    TaskList,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputMode {
    Normal,
    Search,
    Dialog,
    Help,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VimChord {
    None,
    WaitingG,
}

pub struct App {
    pub current_path: PathBuf,
    pub entries: Vec<FsEntry>,
    pub cursor: usize,
    pub scroll_offset: usize,

    // Size scanning
    pub scanner: Option<Scanner>,
    pub sizes: HashMap<PathBuf, u64>,
    pub scanning: bool,
    pub scan_start: Option<Instant>,
    pub total_size: u64,
    pub sorted_after_scan: bool,

    // Selection
    pub selected: HashSet<PathBuf>,

    // Input
    pub input_mode: InputMode,
    pub vim_chord: VimChord,

    // Search
    pub search_query: String,
    pub search_matches: Vec<usize>,
    pub search_match_idx: usize,

    // Dialog
    pub dialog: Option<Dialog>,

    // Actions
    pub storage: StorageManager,
    pub archive_manager: ArchiveManager,

    // UI state
    pub should_quit: bool,
    pub last_error: Option<(String, Instant)>,

    // Visited directory cache (for sizes)
    pub size_cache: HashMap<PathBuf, HashMap<PathBuf, u64>>,

    // Track cursor item for stable cursor during sort
    pub cursor_path: Option<PathBuf>,
}

impl App {
    pub fn new(start_path: PathBuf) -> Self {
        let mut app = App {
            current_path: start_path.clone(),
            entries: Vec::new(),
            cursor: 0,
            scroll_offset: 0,
            scanner: None,
            sizes: HashMap::new(),
            scanning: false,
            scan_start: None,
            total_size: 0,
            sorted_after_scan: false,
            selected: HashSet::new(),
            input_mode: InputMode::Normal,
            vim_chord: VimChord::None,
            search_query: String::new(),
            search_matches: Vec::new(),
            search_match_idx: 0,
            dialog: None,
            storage: StorageManager::new(),
            archive_manager: ArchiveManager::new(),
            should_quit: false,
            last_error: None,
            size_cache: HashMap::new(),
            cursor_path: None,
        };
        app.navigate_to(&start_path);
        app
    }

    pub fn rescan(&mut self) {
        // Clear current sizes so navigate_to won't re-cache them
        self.sizes.clear();
        self.size_cache.remove(&self.current_path);
        let path = self.current_path.clone();
        let cursor_path = self.cursor_path.clone();
        self.navigate_to(&path);
        // Restore cursor position
        if let Some(ref tracked) = cursor_path {
            if let Some(idx) = self.entries.iter().position(|e| &e.path == tracked) {
                self.cursor = idx;
                self.cursor_path = Some(tracked.clone());
            }
        }
    }

    pub fn navigate_to(&mut self, path: &Path) {
        // Save current sizes to cache
        if !self.sizes.is_empty() {
            self.size_cache.insert(self.current_path.clone(), self.sizes.clone());
        }

        // Cancel current scan
        if let Some(scanner) = self.scanner.take() {
            scanner.cancel();
        }

        self.current_path = path.to_path_buf();
        self.entries = fs::read_entries(path);
        self.cursor = 0;
        self.scroll_offset = 0;
        self.sorted_after_scan = false;
        self.total_size = 0;

        // Check cache
        if let Some(cached) = self.size_cache.get(path) {
            self.sizes = cached.clone();
            self.apply_sizes();
            self.sort_by_size();
            self.sorted_after_scan = true;
            self.scanning = false;
        } else {
            self.sizes = HashMap::new();
            // Apply any already-known file sizes
            for entry in &mut self.entries {
                if matches!(entry.kind, EntryKind::File) {
                    if let Some(size) = entry.size {
                        self.sizes.insert(entry.path.clone(), size);
                    }
                }
            }
            // Sort alphabetically initially
            self.entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

            // Start scanner
            self.scanning = true;
            self.scan_start = Some(Instant::now());
            self.scanner = Some(Scanner::new(path));
        }

        self.cursor_path = self.entries.first().map(|e| e.path.clone());
    }

    pub fn process_scan_messages(&mut self) {
        let scanner = match &self.scanner {
            Some(s) => s,
            None => return,
        };

        while let Ok(msg) = scanner.rx.try_recv() {
            match msg {
                crate::fs::ScanMessage::SizeUpdate { path, size } => {
                    self.sizes.insert(path.clone(), size);
                    // Update entry size
                    if let Some(entry) = self.entries.iter_mut().find(|e| e.path == path) {
                        entry.size = Some(size);
                    }
                }
                crate::fs::ScanMessage::ScanComplete { path: _, sizes } => {
                    self.sizes = sizes;
                    self.apply_sizes();
                    self.scanning = false;

                    if !self.sorted_after_scan {
                        // Remember current cursor item
                        self.cursor_path = self.entries.get(self.cursor).map(|e| e.path.clone());
                        self.sort_by_size();
                        // Restore cursor to tracked item
                        if let Some(ref tracked) = self.cursor_path {
                            if let Some(idx) = self.entries.iter().position(|e| &e.path == tracked) {
                                self.cursor = idx;
                            }
                        }
                        self.sorted_after_scan = true;
                    }

                    self.scanner = None;
                    break;
                }
            }
        }

        self.total_size = self.sizes.values().sum();
    }

    fn apply_sizes(&mut self) {
        for entry in &mut self.entries {
            if let Some(&size) = self.sizes.get(&entry.path) {
                entry.size = Some(size);
            }
        }
        self.total_size = self.sizes.values().sum();
    }

    fn sort_by_size(&mut self) {
        self.entries.sort_by(|a, b| {
            let sa = a.size.unwrap_or(0);
            let sb = b.size.unwrap_or(0);
            sb.cmp(&sa)
        });
    }

    pub fn enter_directory(&mut self) {
        if let Some(entry) = self.entries.get(self.cursor) {
            match &entry.kind {
                EntryKind::Directory => {
                    let path = entry.path.clone();
                    self.navigate_to(&path);
                }
                EntryKind::PermissionDenied => {
                    // Ignore
                }
                _ => {
                    // Do nothing for files/symlinks
                }
            }
        }
    }

    pub fn go_back(&mut self) {
        if let Some(parent) = self.current_path.parent() {
            let parent = parent.to_path_buf();
            let old_dir = self.current_path.clone();
            self.navigate_to(&parent);
            // Try to set cursor on the directory we came from
            if let Some(idx) = self.entries.iter().position(|e| e.path == old_dir) {
                self.cursor = idx;
                self.cursor_path = Some(old_dir);
            }
        } else {
            // At root /
            self.should_quit = true;
        }
    }

    pub fn move_cursor_down(&mut self) {
        if !self.entries.is_empty() && self.cursor < self.entries.len() - 1 {
            self.cursor += 1;
            self.cursor_path = self.entries.get(self.cursor).map(|e| e.path.clone());
        }
    }

    pub fn move_cursor_up(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.cursor_path = self.entries.get(self.cursor).map(|e| e.path.clone());
        }
    }

    pub fn move_to_top(&mut self) {
        self.cursor = 0;
        self.cursor_path = self.entries.first().map(|e| e.path.clone());
    }

    pub fn move_to_bottom(&mut self) {
        if !self.entries.is_empty() {
            self.cursor = self.entries.len() - 1;
            self.cursor_path = self.entries.last().map(|e| e.path.clone());
        }
    }

    pub fn toggle_selection(&mut self) {
        if let Some(entry) = self.entries.get(self.cursor) {
            // Don't allow selecting locked items
            if self.archive_manager.is_locked(&entry.path) {
                return;
            }
            let path = entry.path.clone();
            if self.selected.contains(&path) {
                self.selected.remove(&path);
            } else {
                self.selected.insert(path);
            }
        }
    }

    pub fn current_entry(&self) -> Option<&FsEntry> {
        self.entries.get(self.cursor)
    }

    /// Get entries to act upon: selected if any, else current cursor entry
    pub fn action_targets(&self) -> Vec<PathBuf> {
        if self.selected.is_empty() {
            self.current_entry()
                .map(|e| vec![e.path.clone()])
                .unwrap_or_default()
        } else {
            self.selected.iter().cloned().collect()
        }
    }

    pub fn total_size_of_paths(&self, paths: &[PathBuf]) -> u64 {
        paths
            .iter()
            .filter_map(|p| self.sizes.get(p))
            .sum()
    }

    pub fn request_delete(&mut self) {
        let targets = self.action_targets();
        if targets.is_empty() {
            return;
        }

        // Check for storage protection
        for path in &targets {
            if self.storage.is_storage(path) {
                self.set_error("Cannot delete storage folder");
                return;
            }
        }

        let total_size = self.total_size_of_paths(&targets);
        self.dialog = Some(Dialog::ConfirmDelete {
            paths: targets,
            total_size,
        });
        self.input_mode = InputMode::Dialog;
    }

    pub fn request_zip(&mut self, to_storage: bool) {
        if to_storage && !self.storage.has_storage() {
            self.set_error("No storage folder set");
            return;
        }

        let targets = self.action_targets();
        if targets.is_empty() {
            return;
        }

        // Check for storage protection
        for path in &targets {
            if self.storage.is_storage(path) {
                self.set_error("Cannot delete storage folder");
                return;
            }
        }

        // Check for symlink or single file
        if targets.len() == 1 {
            let path = &targets[0];
            if let Some(entry) = self.entries.iter().find(|e| &e.path == path) {
                if entry.is_symlink() {
                    self.dialog = Some(Dialog::ConfirmSymlinkArchive {
                        path: path.clone(),
                        to_storage,
                    });
                    self.input_mode = InputMode::Dialog;
                    return;
                }
                if matches!(entry.kind, EntryKind::File) {
                    self.dialog = Some(Dialog::ConfirmSingleFileArchive {
                        path: path.clone(),
                        to_storage,
                    });
                    self.input_mode = InputMode::Dialog;
                    return;
                }
            }
        }

        // Check for existing zip files
        for path in &targets {
            let zip_name = format!("{}.zip", path.file_name().unwrap_or_default().to_string_lossy());
            let zip_path = path.parent().unwrap_or(path).join(&zip_name);
            if zip_path.exists() {
                self.dialog = Some(Dialog::OverwriteZip {
                    path: path.clone(),
                    to_storage,
                });
                self.input_mode = InputMode::Dialog;
                return;
            }
        }

        self.dialog = Some(Dialog::ConfirmZip {
            paths: targets,
            to_storage,
        });
        self.input_mode = InputMode::Dialog;
    }

    pub fn execute_delete(&mut self, paths: Vec<PathBuf>) {
        let mut deleted_size: u64 = 0;
        let mut all_in_current = true;

        for path in &paths {
            if path.parent() != Some(&self.current_path) {
                all_in_current = false;
            }
            deleted_size += self.sizes.get(path).copied().unwrap_or(0);

            if let Err(e) = crate::actions::delete_to_trash(path) {
                self.set_error(&e);
                return;
            }

            self.selected.remove(path);
            self.sizes.remove(path);
        }

        if all_in_current {
            // Incremental recalculation
            self.entries.retain(|e| !paths.contains(&e.path));
            self.total_size = self.total_size.saturating_sub(deleted_size);
            if self.cursor >= self.entries.len() && !self.entries.is_empty() {
                self.cursor = self.entries.len() - 1;
            }
        } else {
            // Cross-folder deletion - full rescan
            self.navigate_to(&self.current_path.clone());
        }
    }

    pub fn execute_zip(&mut self, paths: Vec<PathBuf>, to_storage: bool) {
        let storage = if to_storage {
            self.storage.storage_path.clone()
        } else {
            None
        };

        for path in paths {
            self.archive_manager.start_archive(&path, storage.as_deref());
        }
    }

    pub fn set_storage(&mut self) {
        if let Some(entry) = self.current_entry() {
            if matches!(entry.kind, EntryKind::Directory) {
                let path = entry.path.clone();
                self.storage.set_storage(path);
            }
        }
    }

    pub fn open_in_finder(&mut self) {
        if let Some(entry) = self.current_entry() {
            let path = entry.path.clone();
            let _ = std::process::Command::new("open")
                .arg("-R")
                .arg(&path)
                .spawn();
        }
    }

    pub fn start_search(&mut self) {
        self.input_mode = InputMode::Search;
        self.search_query.clear();
        self.search_matches.clear();
        self.search_match_idx = 0;
    }

    pub fn update_search(&mut self) {
        let query = self.search_query.to_lowercase();
        self.search_matches = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.name.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect();
        self.search_match_idx = 0;

        if let Some(&first) = self.search_matches.first() {
            self.cursor = first;
            self.cursor_path = self.entries.get(first).map(|e| e.path.clone());
        }
    }

    pub fn search_next(&mut self) {
        if self.search_matches.is_empty() {
            return;
        }
        self.search_match_idx = (self.search_match_idx + 1) % self.search_matches.len();
        self.cursor = self.search_matches[self.search_match_idx];
        self.cursor_path = self.entries.get(self.cursor).map(|e| e.path.clone());
    }

    pub fn search_prev(&mut self) {
        if self.search_matches.is_empty() {
            return;
        }
        if self.search_match_idx == 0 {
            self.search_match_idx = self.search_matches.len() - 1;
        } else {
            self.search_match_idx -= 1;
        }
        self.cursor = self.search_matches[self.search_match_idx];
        self.cursor_path = self.entries.get(self.cursor).map(|e| e.path.clone());
    }

    pub fn set_error(&mut self, msg: &str) {
        self.last_error = Some((msg.to_string(), Instant::now()));
    }

    pub fn process_archive_messages(&mut self) {
        self.archive_manager.process_messages();

        // Check for completed tasks - refresh entries
        let completed: Vec<PathBuf> = self.archive_manager.all_tasks().iter()
            .filter(|t| matches!(t.status, crate::actions::ArchiveStatus::Completed { .. }))
            .map(|t| t.source_path.clone())
            .collect();

        if !completed.is_empty() {
            // Refresh directory listing
            let current = self.current_path.clone();
            self.entries = crate::fs::read_entries(&current);
            self.apply_sizes();
            if self.sorted_after_scan {
                self.sort_by_size();
            }
            if self.cursor >= self.entries.len() && !self.entries.is_empty() {
                self.cursor = self.entries.len() - 1;
            }
            self.archive_manager.remove_completed();
        }
    }

    pub fn request_quit(&mut self) {
        let active = self.archive_manager.active_tasks().len();
        if active > 0 {
            self.dialog = Some(Dialog::ConfirmQuit { active_tasks: active });
            self.input_mode = InputMode::Dialog;
        } else {
            self.should_quit = true;
        }
    }

    pub fn show_help(&mut self) {
        if self.input_mode == InputMode::Help {
            self.input_mode = InputMode::Normal;
        } else {
            self.input_mode = InputMode::Help;
        }
    }

    pub fn show_task_list(&mut self) {
        self.dialog = Some(Dialog::TaskList);
        self.input_mode = InputMode::Dialog;
    }
}
