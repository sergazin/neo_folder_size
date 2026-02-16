use std::path::PathBuf;

#[derive(Debug, Default)]
pub struct StorageManager {
    pub storage_path: Option<PathBuf>,
}

impl StorageManager {
    pub fn new() -> Self {
        Self { storage_path: None }
    }

    pub fn set_storage(&mut self, path: PathBuf) {
        if self.storage_path.as_ref() == Some(&path) {
            // Toggle off
            self.storage_path = None;
        } else {
            self.storage_path = Some(path);
        }
    }

    pub fn is_storage(&self, path: &PathBuf) -> bool {
        self.storage_path.as_ref() == Some(path)
    }

    pub fn has_storage(&self) -> bool {
        self.storage_path.is_some()
    }
}
