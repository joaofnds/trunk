use crate::line_origin::Refusal;
use crate::shown_file::ShownFile;
use crate::shown_file::test_sides::{
    STAGED, UNSTAGED, link_tree, origins, refusal, signature, stage_entry, write,
};
use crate::test_repo::{commit_files, fixture, head_commit, stage};
use git2::build::CheckoutBuilder;
use std::fs;
use std::path::Path;

#[test]
fn refuses_a_submodule() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("other", Some("x\n"))]);
    let head = repo.find_commit(head_commit(&repo)).unwrap();
    let mut tree = repo.treebuilder(Some(&head.tree().unwrap())).unwrap();
    tree.insert("module", head.id(), 0o160_000).unwrap();
    let tree = repo.find_tree(tree.write().unwrap()).unwrap();
    let commit = repo
        .commit(None, &signature(), &signature(), "gitlink", &tree, &[&head])
        .unwrap();

    assert_eq!(
        refusal(&repo, ShownFile::Commit(commit), "module"),
        Refusal::Submodule
    );
}

#[test]
fn writes_a_file_that_replaces_a_staged_symlink_by_unstaged() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("target", Some("a\n"))]);
    let commit = link_tree(&repo, "f", "target");
    let mut index = repo.index().unwrap();
    index
        .read_tree(&repo.find_commit(commit).unwrap().tree().unwrap())
        .unwrap();
    index.write().unwrap();
    write(&repo, "f", b"a\n");

    assert_eq!(origins(&repo, ShownFile::WorkingTree, "f"), vec![UNSTAGED]);
}

#[test]
fn writes_a_file_staged_as_a_rename_of_a_symlink_by_staged() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("other", Some("x\n"))]);
    let target = "a target path long enough to read as similar\n";
    let commit = link_tree(&repo, "link", target);
    let mut index = repo.index().unwrap();
    index
        .read_tree(&repo.find_commit(commit).unwrap().tree().unwrap())
        .unwrap();
    index.remove_path(Path::new("link")).unwrap();
    index.write().unwrap();
    stage_entry(
        &repo,
        b"file",
        repo.blob(target.as_bytes()).unwrap(),
        0o100_644,
    );

    assert_eq!(origins(&repo, ShownFile::Index, "file"), vec![STAGED]);
}

#[test]
fn refuses_the_working_tree_of_a_submodule() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("other", Some("x\n"))]);
    stage_entry(&repo, b"module", head_commit(&repo), 0o160_000);
    fs::create_dir(dir.path().join("module")).unwrap();

    assert_eq!(
        refusal(&repo, ShownFile::WorkingTree, "module"),
        Refusal::Submodule
    );
}

#[test]
fn refuses_the_index_of_a_submodule() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("other", Some("x\n"))]);
    stage_entry(&repo, b"module", head_commit(&repo), 0o160_000);

    assert_eq!(
        refusal(&repo, ShownFile::Index, "module"),
        Refusal::Submodule
    );
}

#[test]
fn refuses_a_symlink_in_a_commit() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("target", Some("a\n"))]);
    let commit = link_tree(&repo, "link", "target");

    assert_eq!(
        refusal(&repo, ShownFile::Commit(commit), "link"),
        Refusal::Symlink
    );
}

#[test]
#[cfg(unix)]
fn refuses_a_symlink_in_the_working_tree() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("target", Some("a\n"))]);
    std::os::unix::fs::symlink("target", dir.path().join("link")).unwrap();

    assert_eq!(
        refusal(&repo, ShownFile::WorkingTree, "link"),
        Refusal::Symlink
    );
}

#[test]
fn refuses_a_symlink_checked_out_as_a_plain_file() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("target", Some("a\n"))]);
    link_tree(&repo, "link", "target");
    repo.config()
        .unwrap()
        .set_bool("core.symlinks", false)
        .unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();

    assert_eq!(
        refusal(&repo, ShownFile::WorkingTree, "link"),
        Refusal::Symlink
    );
}

#[test]
fn writes_a_file_that_replaced_a_symlink_by_its_own_change() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("target", Some("a\n"))]);
    link_tree(&repo, "f", "target");
    write(&repo, "f", b"a\n");
    stage(&repo, &[("f", "a\n")]);

    assert_eq!(origins(&repo, ShownFile::WorkingTree, "f"), vec![STAGED]);
}
