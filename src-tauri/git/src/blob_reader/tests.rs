use super::test_repo::with_three_revs;
use super::*;
use crate::test_repo::{commit_files, delete_loose_object, fixture, head_commit};

#[test]
fn a_nul_in_the_first_8000_bytes_reads_as_binary() {
    let mut bytes = vec![b'a'; 8000];
    bytes[7999] = 0;

    assert!(is_binary(&bytes));
}

#[test]
fn control_bytes_without_a_nul_read_as_text() {
    assert!(!is_binary(&[1, 2, 3, b'\n', b'A']));
}

#[test]
fn a_nul_past_the_first_8000_bytes_reads_as_text() {
    let mut bytes = vec![b'a'; 8001];
    bytes[8000] = 0;

    assert!(!is_binary(&bytes));
}

#[test]
fn reads_head_blob() {
    let (_dir, repo, _oid) = with_three_revs();
    let bytes = read_file_at(&repo, "doc.md", &RevSpec::Head).unwrap();
    assert_eq!(bytes, b"committed");
}

#[test]
fn reads_index_blob() {
    let (_dir, repo, _oid) = with_three_revs();
    let bytes = read_file_at(&repo, "doc.md", &RevSpec::Index).unwrap();
    assert_eq!(bytes, b"staged");
}

#[test]
fn reads_working_tree_file() {
    let (_dir, repo, _oid) = with_three_revs();
    let bytes = read_file_at(&repo, "doc.md", &RevSpec::WorkingTree).unwrap();
    assert_eq!(bytes, b"workdir");
}

#[cfg(unix)]
#[test]
fn generic_working_tree_reads_follow_an_in_root_symlink() {
    let (dir, repo, _oid) = with_three_revs();
    std::fs::write(dir.path().join("target.md"), "linked target").unwrap();
    std::os::unix::fs::symlink("target.md", dir.path().join("link.md")).unwrap();

    let bytes = read_file_at(&repo, "link.md", &RevSpec::WorkingTree).unwrap();

    assert_eq!(bytes, b"linked target");
}

#[test]
fn a_missing_working_tree_file_reads_as_not_found() {
    let (_dir, repo, _oid) = with_three_revs();

    let err = read_file_at(&repo, "gone.md", &RevSpec::WorkingTree).unwrap_err();

    assert_eq!(err.code, Code::NotFound, "{err:?}");
}

#[cfg(unix)]
#[test]
fn a_working_tree_file_the_os_cannot_resolve_is_an_io_error() {
    let (dir, repo, _oid) = with_three_revs();
    std::os::unix::fs::symlink("loop_b.md", dir.path().join("loop_a.md")).unwrap();
    std::os::unix::fs::symlink("loop_a.md", dir.path().join("loop_b.md")).unwrap();

    let err = read_file_at(&repo, "loop_a.md", &RevSpec::WorkingTree).unwrap_err();

    assert_eq!(err.code, Code::IoError, "{err:?}");
}

#[test]
fn reads_commit_blob() {
    let (_dir, repo, oid) = with_three_revs();
    let rev = RevSpec::Commit { oid: oid.into() };
    let bytes = read_file_at(&repo, "doc.md", &rev).unwrap();
    assert_eq!(bytes, b"committed");
}

#[test]
fn a_file_the_commit_lacks_reads_as_not_found() {
    let (_dir, repo, oid) = with_three_revs();
    let rev = RevSpec::Commit { oid: oid.into() };

    let err = read_file_at(&repo, "gone.md", &rev).unwrap_err();

    assert_eq!(err.code, Code::NotFound, "{err:?}");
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

    let err = read_file_at(&reopened, "docs/guide.md", &rev).unwrap_err();

    assert_eq!(err.code, Code::GitError, "{err:?}");
}

#[test]
fn empty_rev_reads_as_not_found() {
    let (_dir, repo, _oid) = with_three_revs();
    let err = read_file_at(&repo, "doc.md", &RevSpec::Empty).unwrap_err();
    assert_eq!(
        err.code,
        Code::NotFound,
        "the Empty rev has no file at any path: {err:?}"
    );
}

#[test]
fn rejects_working_tree_path_escape() {
    let (_dir, repo, _oid) = with_three_revs();
    let err =
        read_file_at(&repo, "../../../../../../etc/hosts", &RevSpec::WorkingTree).unwrap_err();
    // A path resolving outside the repo is either rejected as an escape or
    // never found — both keep the file's bytes from leaving the sandbox.
    assert!(
        err.code == Code::PathEscape || err.code == Code::NotFound,
        "expected escape/not_found, got {:?}",
        err.code
    );
}

#[test]
fn rev_url_token_round_trips() {
    let revs = [
        RevSpec::WorkingTree,
        RevSpec::Index,
        RevSpec::Head,
        RevSpec::Empty,
        RevSpec::Commit {
            oid: "deadbeef".repeat(5).parse().unwrap(),
        },
    ];

    let read_back = revs
        .clone()
        .map(|rev| RevSpec::from_url_token(&rev.to_url_token()).unwrap());

    assert_eq!(read_back, revs);
}

#[test]
fn rev_url_token_rejects_garbage() {
    assert!(RevSpec::from_url_token("not-a-rev").is_err());
}
