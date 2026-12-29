use super::test_repo::with_three_revs;
use super::*;
use crate::test_repo::{commit_files, delete_loose_object, fixture, head_commit};

#[test]
fn reads_head_blob() {
    let (_dir, repo, _oid) = with_three_revs();
    let bytes = read_file_at(&repo, &"doc.md".into(), &RevSpec::Head).unwrap();
    assert_eq!(bytes, b"committed");
}

#[test]
fn reads_index_blob() {
    let (_dir, repo, _oid) = with_three_revs();
    let bytes = read_file_at(&repo, &"doc.md".into(), &RevSpec::Index).unwrap();
    assert_eq!(bytes, b"staged");
}

#[test]
fn reads_working_tree_file() {
    let (_dir, repo, _oid) = with_three_revs();
    let bytes = read_file_at(&repo, &"doc.md".into(), &RevSpec::WorkingTree).unwrap();
    assert_eq!(bytes, b"workdir");
}

#[cfg(unix)]
#[test]
fn generic_working_tree_reads_follow_an_in_root_symlink() {
    let (dir, repo, _oid) = with_three_revs();
    std::fs::write(dir.path().join("target.md"), "linked target").unwrap();
    std::os::unix::fs::symlink("target.md", dir.path().join("link.md")).unwrap();

    let bytes = read_file_at(&repo, &"link.md".into(), &RevSpec::WorkingTree).unwrap();

    assert_eq!(bytes, b"linked target");
}

#[test]
fn a_missing_working_tree_file_reads_as_not_found() {
    let (_dir, repo, _oid) = with_three_revs();

    let error = read_file_at(&repo, &"gone.md".into(), &RevSpec::WorkingTree).unwrap_err();

    assert_eq!(error.code, Code::NotFound, "{error:?}");
}

#[cfg(unix)]
#[test]
fn a_working_tree_file_the_os_cannot_resolve_is_an_io_error() {
    let (dir, repo, _oid) = with_three_revs();
    std::os::unix::fs::symlink("loop_b.md", dir.path().join("loop_a.md")).unwrap();
    std::os::unix::fs::symlink("loop_a.md", dir.path().join("loop_b.md")).unwrap();

    let error = read_file_at(&repo, &"loop_a.md".into(), &RevSpec::WorkingTree).unwrap_err();

    assert_eq!(error.code, Code::IoError, "{error:?}");
}

#[test]
fn reads_commit_blob() {
    let (_dir, repo, oid) = with_three_revs();
    let rev = RevSpec::Commit { oid: oid.into() };
    let bytes = read_file_at(&repo, &"doc.md".into(), &rev).unwrap();
    assert_eq!(bytes, b"committed");
}

#[test]
fn a_file_the_commit_lacks_reads_as_not_found() {
    let (_dir, repo, oid) = with_three_revs();
    let rev = RevSpec::Commit { oid: oid.into() };

    let error = read_file_at(&repo, &"gone.md".into(), &rev).unwrap_err();

    assert_eq!(error.code, Code::NotFound, "{error:?}");
}

#[test]
fn a_file_in_a_folder_the_repository_does_not_hold_is_not_read_as_absent() {
    let (dir, repo) = fixture();
    std::fs::create_dir(dir.path().join("docs")).unwrap();
    commit_files(&repo, &[("docs/guide.md", Some("text"))]);
    let docs = repo.head().unwrap().peel_to_tree().unwrap();
    delete_loose_object(&repo, docs.get_name("docs").unwrap().id());
    let rev = RevSpec::Commit {
        oid: head_commit(&repo).into(),
    };
    let reopened = git2::Repository::open(dir.path()).unwrap();

    let error = read_file_at(&reopened, &"docs/guide.md".into(), &rev).unwrap_err();

    assert_eq!(error.code, Code::GitError, "{error:?}");
}

#[test]
fn empty_rev_reads_as_not_found() {
    let (_dir, repo, _oid) = with_three_revs();
    let error = read_file_at(&repo, &"doc.md".into(), &RevSpec::Empty).unwrap_err();
    assert_eq!(
        error.code,
        Code::NotFound,
        "the Empty rev has no file at any path: {error:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_link_that_leaves_the_repository_is_not_followed() {
    let (dir, repo, _oid) = with_three_revs();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("secret.md"), "secret").unwrap();
    std::os::unix::fs::symlink(outside.path().join("secret.md"), dir.path().join("link.md"))
        .unwrap();

    let error = read_file_at(&repo, &"link.md".into(), &RevSpec::WorkingTree).unwrap_err();

    assert_eq!(error.code, Code::PathEscape);
}

#[test]
fn a_path_that_climbs_out_of_the_repository_is_invalid() {
    let (_dir, repo, _oid) = with_three_revs();
    let error = read_file_at(
        &repo,
        &"../../../../../../etc/hosts".into(),
        &RevSpec::WorkingTree,
    )
    .unwrap_err();

    assert_eq!(error.code, Code::InvalidPath);
}
