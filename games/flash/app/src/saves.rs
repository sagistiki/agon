//! A Flash game's saves (its SharedObjects), kept on disk as Ruffle's own player keeps them: one
//! `.sol` file per save, under a folder named for where the game came from.

use std::path::{Component, PathBuf};

use ruffle_core::backend::storage::StorageBackend;

pub struct Saves {
    dir: PathBuf,
}

impl Saves {
    pub fn new(dir: PathBuf) -> Saves {
        Saves { dir }
    }

    /// The file of a save, or none when its name would leave the folder.
    fn path(&self, name: &str) -> Option<PathBuf> {
        let relative = PathBuf::from(format!("{name}.sol"));
        relative.components().all(|c| matches!(c, Component::Normal(_))).then(|| self.dir.join(relative))
    }
}

impl StorageBackend for Saves {
    fn get(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(name)?).ok()
    }

    fn put(&mut self, name: &str, value: &[u8]) -> bool {
        let Some(path) = self.path(name) else { return false };
        if let Some(parent) = path.parent()
            && std::fs::create_dir_all(parent).is_err()
        {
            return false;
        }
        std::fs::write(path, value).is_ok()
    }

    fn remove_key(&mut self, name: &str) {
        if let Some(path) = self.path(name) {
            let _ = std::fs::remove_file(path);
        }
    }
}
