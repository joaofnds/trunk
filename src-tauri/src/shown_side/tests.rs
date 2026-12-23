use super::*;
use trunk_git::test_repo::{commit_files, fixture, head_commit};

#[test]
fn a_stash_shows_as_a_stash_whatever_the_store_says() {
    let (dir, mut repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("one\n"))]);
    std::fs::write(dir.path().join("a.txt"), "mine\n").unwrap();
    let stasher = git2::Signature::now("Mia", "mia@example.invalid").unwrap();
    let stash = repo.stash_save(&stasher, "wip", None).unwrap();

    let shown = shown_commit(dir.path(), stash, Provenance::Minted).unwrap();

    assert_eq!(shown, ShownFile::Stash(stash));
}

#[test]
fn a_minted_commit_shows_as_a_snapshot() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("one\n"))]);
    let head = head_commit(&repo);

    let shown = shown_commit(dir.path(), head, Provenance::Minted).unwrap();

    assert_eq!(shown, ShownFile::Snapshot(head));
}

#[test]
fn a_commit_the_store_never_recorded_shows_as_a_commit() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("one\n"))]);
    let head = head_commit(&repo);

    let shown = shown_commit(dir.path(), head, Provenance::Unrecorded).unwrap();

    assert_eq!(shown, ShownFile::Commit(head));
}

#[test]
fn a_side_that_shows_no_file_is_refused() {
    let refused = Side::try_from(RevSpec::Empty).unwrap_err();

    assert_eq!(refused.code, Code::BlameRev);
}
