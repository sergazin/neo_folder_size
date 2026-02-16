use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    Directory,
    File,
    Symlink { target: PathBuf },
    PermissionDenied,
}

#[derive(Debug, Clone)]
pub struct FsEntry {
    pub name: String,
    pub path: PathBuf,
    pub kind: EntryKind,
    pub size: Option<u64>,
    pub modified: Option<SystemTime>,
    pub is_hidden: bool,
}

impl FsEntry {
    pub fn icon(&self) -> &str {
        match &self.kind {
            EntryKind::Directory => "\u{1F4C1}",
            EntryKind::File => "\u{1F4C4}",
            EntryKind::Symlink { .. } => "\u{1F517}",
            EntryKind::PermissionDenied => "\u{1F512}",
        }
    }

    pub fn is_symlink(&self) -> bool {
        matches!(self.kind, EntryKind::Symlink { .. })
    }
}

pub fn format_size(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * KIB;
    const GIB: u64 = 1024 * MIB;
    const TIB: u64 = 1024 * GIB;

    if bytes >= TIB {
        format!("{:.1} TiB", bytes as f64 / TIB as f64)
    } else if bytes >= GIB {
        format!("{:.1} GiB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{:.1} MiB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes as f64 / KIB as f64)
    } else {
        format!("{} B", bytes)
    }
}

pub fn format_percentage(size: u64, total: u64) -> String {
    if total == 0 {
        return "0%".to_string();
    }
    let pct = (size as f64 / total as f64) * 100.0;
    if pct < 1.0 && pct > 0.0 {
        "<1%".to_string()
    } else {
        format!("{:.0}%", pct)
    }
}
