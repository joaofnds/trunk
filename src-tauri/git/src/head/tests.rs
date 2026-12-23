use crate::error::Code;
use crate::head;
use crate::test_repo::{commit_files, fixture, head_commit};

#[test]
fn on_a_branch_with_commits_it_names_the_last_one_and_its_tree() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("a\n"))]);
    let last = repo.find_commit(head_commit(&repo)).unwrap();

    let commit = head::commit_id(&repo).unwrap();
    let tree = head::tree(&repo).unwrap().map(|tree| tree.id());

    assert_eq!(
        (commit, tree),
        (Some(last.id().into()), Some(last.tree_id()))
    );
}

#[test]
fn on_a_branch_with_no_commit_it_names_nothing() {
    let (_dir, repo) = fixture();

    let commit = head::commit_id(&repo).unwrap();
    let tree = head::tree(&repo).unwrap();

    assert_eq!((commit, tree.is_none()), (None, true));
}

#[test]
fn a_head_that_will_not_read_is_not_a_branch_with_no_commit() {
    let (dir, repo) = fixture();
    std::fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/a..b\n").unwrap();

    let error = head::commit(&repo).unwrap_err();

    assert_ne!(error.code, Code::GitUnbornBranch);
}
