pub mod entry;
pub mod scanner;

pub use entry::{EntryKind, FsEntry, format_percentage, format_size};
pub use scanner::{ScanMessage, Scanner};

use std::fs;
use std::path::Path;

/// Read directory entries (non-recursive, immediate children only)
pub fn read_entries(path: &Path) -> Vec<FsEntry> {
    let mut entries = Vec::new();

    let read_dir = match fs::read_dir(path) {
        Ok(rd) => rd,
        Err(_) => return entries,
    };

    for dir_entry in read_dir.flatten() {
        let entry_path = dir_entry.path();
        let name = dir_entry
            .file_name()
            .to_string_lossy()
            .to_string();
        let is_hidden = name.starts_with('.');

        let symlink_meta = match fs::symlink_metadata(&entry_path) {
            Ok(m) => m,
            Err(_) => {
                entries.push(FsEntry {
                    name,
                    path: entry_path,
                    kind: EntryKind::PermissionDenied,
                    size: None,
                    modified: None,
                    is_hidden,
                });
                continue;
            }
        };

        let modified = symlink_meta.modified().ok();

        if symlink_meta.is_symlink() {
            let target = fs::read_link(&entry_path).unwrap_or_default();
            entries.push(FsEntry {
                name,
                path: entry_path,
                kind: EntryKind::Symlink { target },
                size: Some(0),
                modified,
                is_hidden,
            });
        } else if symlink_meta.is_dir() {
            // Check if we can read the directory
            match fs::read_dir(&entry_path) {
                Ok(_) => {
                    entries.push(FsEntry {
                        name,
                        path: entry_path,
                        kind: EntryKind::Directory,
                        size: None,
                        modified,
                        is_hidden,
                    });
                }
                Err(_) => {
                    entries.push(FsEntry {
                        name,
                        path: entry_path,
                        kind: EntryKind::PermissionDenied,
                        size: None,
                        modified,
                        is_hidden,
                    });
                }
            }
        } else {
            entries.push(FsEntry {
                name,
                path: entry_path,
                kind: EntryKind::File,
                size: Some(symlink_meta.len()),
                modified,
                is_hidden,
            });
        }
    }

    entries
}
