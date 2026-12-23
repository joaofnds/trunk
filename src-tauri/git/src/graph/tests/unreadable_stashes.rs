use super::super::snapshot;
use super::rows::summaries;
use super::shapes::backdated_stashes::backdated_stash_repo;
use super::shapes::opened;
use crate::graph_input::RefVisibility;

fn delete_loose_object(repo_path: &std::path::Path, oid: git2::Oid) {
    let hex = oid.to_string();
    let path = repo_path
        .join(".git/objects")
        .join(&hex[..2])
        .join(&hex[2..]);
    std::fs::remove_file(&path).unwrap_or_else(|e| panic!("removing {}: {e}", path.display()));
}

/// R3: pushing stashes into the walk newly exposes their objects to it. A corrupt or
/// manually-pruned object store must cost the graph that one stash, not every row in the repo.
#[test]
fn unreadable_stash_commit_is_skipped() {
    let (directory, repo) = backdated_stash_repo();
    let stash_oid = repo.refname_to_id("refs/stash").unwrap();
    delete_loose_object(directory.path(), stash_oid);

    let (_directory, mut repo) = opened(directory);
    let result = snapshot(&mut repo, &RefVisibility::default()).map(|s| s.layout());

    let commits = result
        .expect("an unreadable stash commit must not blank the graph")
        .commits;
    assert_eq!(summaries(&commits), ["Add app", "Add notes"]);
}

/// The same failure one level down, and the one a read of the stash commit alone cannot
/// catch: the stash commit itself reads fine, so the walk only fails when it reaches the
/// index-tree commit.
#[test]
fn unreadable_stash_index_commit_is_skipped() {
    let (directory, repo) = backdated_stash_repo();
    let stash_oid = repo.refname_to_id("refs/stash").unwrap();
    let index_oid = repo.find_commit(stash_oid).unwrap().parent_id(1).unwrap();
    delete_loose_object(directory.path(), index_oid);

    let (_directory, mut repo) = opened(directory);
    let result = snapshot(&mut repo, &RefVisibility::default()).map(|s| s.layout());

    let commits = result
        .expect("an unreadable stash index commit must not blank the graph")
        .commits;
    assert_eq!(summaries(&commits), ["Add app", "Add notes"]);
}
