use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::folder::Folder;

pub(super) struct Home {
    _made: tempfile::TempDir,
    pub(super) path: PathBuf,
}

impl Home {
    pub(super) fn new() -> Self {
        let made = tempfile::tempdir().unwrap();
        let path = made.path().canonicalize().unwrap();

        Self { _made: made, path }
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn at(&self, relative: &str) -> String {
        self.path().join(relative).to_string_lossy().into_owned()
    }

    pub(super) fn folder(&self, relative: &str, seconds: u64) -> PathBuf {
        let made = self.path().join(relative);
        std::fs::create_dir_all(&made).unwrap();
        changed_at(&made, seconds);

        made
    }

    pub(super) fn repository(&self, relative: &str, git: Git, seconds: u64) {
        let made = self.path().join(relative);
        std::fs::create_dir_all(&made).unwrap();
        match git {
            Git::Folder => std::fs::create_dir(made.join(".git")).unwrap(),
            Git::File => std::fs::write(made.join(".git"), "gitdir: /x").unwrap(),
        }
        changed_at(&made, seconds);
    }

    pub(super) fn file(&self, relative: &str) {
        std::fs::write(self.path().join(relative), "").unwrap();
    }

    pub(super) fn list(&self, asked: &str) -> Result<Folder, trunk_git::error::TrunkError> {
        Folder::at(asked, self.path())
    }
}

pub(super) enum Git {
    Folder,
    File,
}

pub(super) fn changed_at(folder: &Path, seconds: u64) {
    std::fs::File::open(folder)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
        .unwrap();
}
