use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::batches::restore_from_index;
use crate::test_repo::{commit_files, fixture};

pub(super) struct Tool {
    pub(super) committed: u32,
    pub(super) edited: u32,
    pub(super) tracks_modes: bool,
}

impl Tool {
    pub(super) fn mode_once_restored(&self) -> u32 {
        let (dir, repo) = fixture();
        let tool = dir.path().join("tool");
        fs::write(&tool, "run\n").unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(self.committed)).unwrap();
        commit_files(&repo, &[("tool", Some("run\n"))]);
        repo.config()
            .unwrap()
            .set_bool("core.filemode", self.tracks_modes)
            .unwrap();
        fs::write(&tool, "draft\n").unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(self.edited)).unwrap();

        restore_from_index(&repo, &["tool"]).unwrap();

        fs::metadata(&tool).unwrap().permissions().mode() & 0o7777
    }
}
