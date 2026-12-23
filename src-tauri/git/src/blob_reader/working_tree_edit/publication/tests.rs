use super::*;
#[cfg(not(target_os = "macos"))]
use cap_fs_ext::DirExt;
#[cfg(not(target_os = "macos"))]
use std::ffi::OsStr;
use xattr::FileExt;

#[test]
fn an_edit_preserves_extended_attributes_and_file_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let (root, repo, _) = crate::blob_reader::test_repo::with_three_revs();
    let path = root.path().join("doc.md");
    let before = std::fs::File::open(&path).unwrap();
    before.set_xattr("user.trunk-merge", b"kept").unwrap();
    before
        .set_permissions(std::fs::Permissions::from_mode(0o640))
        .unwrap();
    drop(before);
    #[cfg(not(target_os = "macos"))]
    let expected_ino = std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&path).unwrap());
    let edit = WorkingTreeEdit::open(&repo, "doc.md").unwrap();

    edit.replace(&repo, b"updated").unwrap();

    let after = std::fs::File::open(path).unwrap();
    #[cfg(not(target_os = "macos"))]
    assert_eq!(
        std::os::unix::fs::MetadataExt::ino(&after.metadata().unwrap()),
        expected_ino
    );
    assert_eq!(
        after.get_xattr("user.trunk-merge").unwrap().unwrap(),
        b"kept"
    );
    assert_eq!(
        after.metadata().unwrap().permissions().mode() & 0o777,
        0o640
    );
}

#[cfg(not(target_os = "macos"))]
#[test]
fn a_failed_byte_rollback_keeps_the_verified_backup_when_the_name_can_be_restored() {
    let (root, repo, _) = crate::blob_reader::test_repo::with_three_revs();
    let edit = WorkingTreeEdit::open(&repo, "doc.md").unwrap();
    edit.directory.create_dir("parked").unwrap();
    let parked = edit.directory.open_dir_nofollow("parked").unwrap();
    edit.directory
        .rename("doc.md", &parked, "original")
        .unwrap();
    parked.write("before", b"complete original").unwrap();
    parked.write("original", b"partial").unwrap();

    let error = unix::restore_after_failure(
        parked,
        &edit.directory,
        OsStr::new("doc.md"),
        std::path::Path::new("parked/original"),
        TrunkError::new(Code::MergeRecovery, "Rollback failed"),
    )
    .unwrap_err();

    assert!(error.message.contains("parked/before"));
    assert_eq!(
        std::fs::read(root.path().join("parked/before")).unwrap(),
        b"complete original"
    );
    assert_eq!(
        std::fs::read(root.path().join("doc.md")).unwrap(),
        b"partial"
    );
}

#[cfg(not(target_os = "macos"))]
#[test]
fn a_new_destination_wins_and_the_displaced_contents_remain_recoverable() {
    let (root, repo, _) = crate::blob_reader::test_repo::with_three_revs();
    let edit = WorkingTreeEdit::open(&repo, "doc.md").unwrap();
    let original = edit.bytes.clone();
    edit.directory.create_dir("parked").unwrap();
    let parked = edit.directory.open_dir_nofollow("parked").unwrap();
    edit.directory
        .rename("doc.md", &parked, "original")
        .unwrap();
    std::fs::write(root.path().join("doc.md"), b"concurrent edit").unwrap();

    let result = edit.install_displaced(&parked, OsStr::new("doc.md"), b"draft");

    assert!(result.is_err());
    assert_eq!(
        std::fs::read(root.path().join("doc.md")).unwrap(),
        b"concurrent edit"
    );
    assert_eq!(parked.read("original").unwrap(), original);
}
