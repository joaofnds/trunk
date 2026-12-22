use super::test_repo::with_three_revs;
use super::*;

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
    let bytes = read_file_at_inner(&repo, "doc.md", &RevSpec::Head).unwrap();
    assert_eq!(bytes, b"committed");
}

#[test]
fn reads_index_blob() {
    let (_dir, repo, _oid) = with_three_revs();
    let bytes = read_file_at_inner(&repo, "doc.md", &RevSpec::Index).unwrap();
    assert_eq!(bytes, b"staged");
}

#[test]
fn reads_working_tree_file() {
    let (_dir, repo, _oid) = with_three_revs();
    let bytes = read_file_at_inner(&repo, "doc.md", &RevSpec::WorkingTree).unwrap();
    assert_eq!(bytes, b"workdir");
}

#[cfg(unix)]
#[test]
fn generic_working_tree_reads_follow_an_in_root_symlink() {
    let (dir, repo, _oid) = with_three_revs();
    std::fs::write(dir.path().join("target.md"), "linked target").unwrap();
    std::os::unix::fs::symlink("target.md", dir.path().join("link.md")).unwrap();

    let bytes = read_file_at_inner(&repo, "link.md", &RevSpec::WorkingTree).unwrap();

    assert_eq!(bytes, b"linked target");
}

#[test]
fn a_missing_working_tree_file_reads_as_not_found() {
    let (_dir, repo, _oid) = with_three_revs();

    let err = read_file_at_inner(&repo, "gone.md", &RevSpec::WorkingTree).unwrap_err();

    assert_eq!(err.code, Code::NotFound, "{err:?}");
}

#[cfg(unix)]
#[test]
fn a_working_tree_file_the_os_cannot_resolve_is_an_io_error() {
    let (dir, repo, _oid) = with_three_revs();
    std::os::unix::fs::symlink("loop_b.md", dir.path().join("loop_a.md")).unwrap();
    std::os::unix::fs::symlink("loop_a.md", dir.path().join("loop_b.md")).unwrap();

    let err = read_file_at_inner(&repo, "loop_a.md", &RevSpec::WorkingTree).unwrap_err();

    assert_eq!(err.code, Code::IoError, "{err:?}");
}

#[test]
fn reads_commit_blob() {
    let (_dir, repo, oid) = with_three_revs();
    let rev = RevSpec::Commit {
        oid: oid.to_string(),
    };
    let bytes = read_file_at_inner(&repo, "doc.md", &rev).unwrap();
    assert_eq!(bytes, b"committed");
}

#[test]
fn empty_rev_reads_as_not_found() {
    let (_dir, repo, _oid) = with_three_revs();
    let err = read_file_at_inner(&repo, "doc.md", &RevSpec::Empty).unwrap_err();
    assert_eq!(
        err.code,
        Code::NotFound,
        "the Empty rev has no file at any path: {err:?}"
    );
}

#[test]
fn rejects_working_tree_path_escape() {
    let (_dir, repo, _oid) = with_three_revs();
    let err = read_file_at_inner(&repo, "../../../../../../etc/hosts", &RevSpec::WorkingTree)
        .unwrap_err();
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
    for rev in [
        RevSpec::WorkingTree,
        RevSpec::Index,
        RevSpec::Head,
        RevSpec::Empty,
        RevSpec::Commit {
            oid: "deadbeef".to_string(),
        },
    ] {
        let token = rev.to_url_token();
        assert_eq!(RevSpec::from_url_token(&token).unwrap(), rev);
    }
}

#[test]
fn rev_url_token_rejects_garbage() {
    assert!(RevSpec::from_url_token("not-a-rev").is_err());
}
