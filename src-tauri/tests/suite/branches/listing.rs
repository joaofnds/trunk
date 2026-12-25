use crate::common::context::TestContext;
use crate::common::snapshots::make_the_object_unreadable;

#[test]
fn list_refs_returns_local_branches() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let refs = ctx.list_refs().expect("list_refs failed");

    assert!(!refs.local.is_empty(), "expected at least 1 local branch");
    let main = refs
        .local
        .iter()
        .find(|b| b.name == "main")
        .expect("expected main branch");
    assert!(main.is_head, "expected main branch to be HEAD");
}

#[test]
fn list_refs_hides_remote_head() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let repo = ctx.repo();
    let head = repo.head().unwrap().target().unwrap();
    repo.reference("refs/remotes/origin/main", head, false, "fetch")
        .unwrap();
    repo.reference_symbolic(
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
        false,
        "clone",
    )
    .unwrap();

    let refs = ctx.list_refs().expect("list_refs failed");

    let names: Vec<&str> = refs.remote.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["origin/main"]);
}

#[test]
fn list_refs_head_flag_tracks_current_branch() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feat")
        .build();

    ctx.checkout_branch("feat").unwrap();

    let refs = ctx.list_refs().expect("list_refs failed");

    let feat = refs
        .local
        .iter()
        .find(|b| b.name == "feat")
        .expect("expected feat branch");
    assert!(feat.is_head, "expected feat branch to be HEAD");

    let main = refs
        .local
        .iter()
        .find(|b| b.name == "main")
        .expect("expected main branch");
    assert!(!main.is_head, "expected main branch NOT to be HEAD");
}

/// `main`, tracking `origin/main`, with two commits it has not pushed.
fn two_commits_ahead() -> TestContext {
    TestContext::builder()
        .with_file("a", "1")
        .with_commit("published")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_tracking("origin", "main")
        .with_file("a", "2")
        .with_commit("local")
        .with_file("a", "3")
        .with_commit("local again")
        .build()
}

fn main_against_its_upstream(ctx: &TestContext) -> (Option<String>, usize, usize) {
    let main = ctx.list_refs().unwrap().local.remove(0);

    (main.upstream, main.ahead, main.behind)
}

#[test]
fn list_refs_counts_a_branch_against_its_upstream() {
    let ctx = two_commits_ahead();

    assert_eq!(
        main_against_its_upstream(&ctx),
        (Some("origin/main".to_owned()), 2, 0)
    );
}

#[test]
fn list_refs_keeps_the_counts_of_an_open_repository_that_has_not_moved() {
    let ctx = two_commits_ahead();
    main_against_its_upstream(&ctx);
    let parent = ctx.resolve_ref("main~1").unwrap();
    make_the_object_unreadable(&ctx, parent.parse().unwrap());

    assert_eq!(
        main_against_its_upstream(&ctx),
        (Some("origin/main".to_owned()), 2, 0)
    );
}
