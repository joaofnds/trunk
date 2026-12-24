use crate::common::context::TestContext;

/// Commits oldest-first, so `oids[0]` is the root.
pub(crate) fn oids_oldest_first(ctx: &TestContext) -> Vec<git2::Oid> {
    let repo = ctx.repo();
    let mut revwalk = repo.revwalk().unwrap();
    revwalk
        .set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)
        .unwrap();
    revwalk.push_head().unwrap();
    revwalk.map(|r| r.unwrap()).collect()
}

/// Commit summaries reachable from HEAD, newest first.
pub(crate) fn summaries_newest_first(ctx: &TestContext) -> Vec<String> {
    let repo = ctx.repo();
    let mut revwalk = repo.revwalk().unwrap();
    revwalk.set_sorting(git2::Sort::TOPOLOGICAL).unwrap();
    revwalk.push_head().unwrap();
    revwalk
        .map(|r| {
            repo.find_commit(r.unwrap())
                .unwrap()
                .summary()
                .ok()
                .flatten()
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

pub(crate) fn full_message_of_head(ctx: &TestContext) -> String {
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    head.message().unwrap_or("").to_string()
}

pub(crate) fn oid_of(ctx: &TestContext, summary: &str) -> git2::Oid {
    let repo = ctx.repo();
    let mut revwalk = repo.revwalk().unwrap();
    revwalk.push_head().unwrap();
    revwalk
        .map(|r| r.unwrap())
        .find(|oid| repo.find_commit(*oid).unwrap().summary().ok().flatten() == Some(summary))
        .unwrap_or_else(|| panic!("no commit named {summary:?} reachable from HEAD"))
}

pub(crate) fn head_of_main(ctx: &TestContext) -> git2::Oid {
    let repo = ctx.repo();
    let head = repo.head().unwrap();
    assert_eq!(
        head.name().ok(),
        Some("refs/heads/main"),
        "main is still checked out"
    );
    head.peel_to_commit().unwrap().id()
}

pub(crate) fn assert_nothing_moved(ctx: &TestContext, head_before: git2::Oid) {
    assert!(
        !ctx.repo().path().join("rebase-merge").exists(),
        "a refused start must not leave a rebase in progress"
    );
    assert_eq!(head_of_main(ctx), head_before);
}
