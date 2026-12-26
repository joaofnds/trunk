use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::batches::restore_from_index;
use crate::test_repo::{commit_files, fixture};

pub(super) fn assert_restored_mode(track_mode: bool, expected: u32) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("tool", Some("run\n"))]);
    let tool = dir.path().join("tool");
    repo.config()
        .unwrap()
        .set_bool("core.filemode", track_mode)
        .unwrap();
    fs::write(&tool, "draft\n").unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o700)).unwrap();

    restore_from_index(&repo, &["tool"]).unwrap();

    assert_eq!(fs::read(&tool).unwrap(), b"run\n");
    assert_eq!(
        fs::metadata(&tool).unwrap().permissions().mode() & 0o777,
        expected
    );
}
