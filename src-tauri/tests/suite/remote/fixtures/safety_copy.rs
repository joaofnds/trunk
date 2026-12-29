use std::path::Path;

use trunk_git::copy_after_pull::CopyAfterPull;
use trunk_git::tree_entry;

use crate::common::context::TestContext;

pub(crate) fn the_kept_copy() -> CopyAfterPull {
    CopyAfterPull::Kept {
        name: "Trunk: changes before pull".to_owned(),
    }
}

pub(crate) fn pull_safety_copy_tree(ctx: &TestContext) -> Option<git2::Oid> {
    let entry = ctx
        .list_stashes()
        .unwrap()
        .into_iter()
        .find(|entry| entry.message.ends_with("Trunk: changes before pull"))?;
    let repo = ctx.repo();
    let commit = repo.find_commit(entry.oid.oid()).unwrap();

    Some(commit.tree_id())
}

pub(crate) fn blob_at(ctx: &TestContext, tree: git2::Oid, file: &str) -> String {
    let repo = ctx.repo();
    let tree = repo.find_tree(tree).unwrap();
    let blob = tree_entry::at(&tree, Path::new(file))
        .unwrap()
        .unwrap()
        .to_object(&repo)
        .unwrap()
        .peel_to_blob()
        .unwrap();

    String::from_utf8(blob.content().to_vec()).unwrap()
}

pub(crate) fn stash_names(ctx: &TestContext) -> Vec<String> {
    ctx.list_stashes()
        .unwrap()
        .into_iter()
        .map(|entry| entry.message)
        .collect()
}
