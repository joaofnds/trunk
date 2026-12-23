use trunk_review::reviewdb;
use trunk_review::reviewdb::Store;

use crate::common::context::TestContext;

pub fn follow(store: &Store, ctx: &TestContext) -> usize {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let mut repo = ctx.repo();
    let captured = trunk_git::graph::capture(&mut repo).unwrap();

    reviewdb::follow::follow(store, &canonical, &repo, &captured.commits, 2_000).unwrap()
}

/// The full pass a working-tree change runs.
pub fn full_recheck(store: &Store, ctx: &TestContext) {
    let canonical = ctx.repo_path().canonicalize().unwrap();

    trunk_review::reviewdb::stale::recompute(store, &canonical).unwrap();
}

/// The narrower pass a ref change runs.
pub fn ref_recheck(store: &Store, ctx: &TestContext) {
    let canonical = ctx.repo_path().canonicalize().unwrap();

    trunk_review::reviewdb::stale::recompute_refs(store, &canonical).unwrap();
}

pub fn recheck(store: &Store, ctx: &TestContext) {
    full_recheck(store, ctx);
    ref_recheck(store, ctx);
}
