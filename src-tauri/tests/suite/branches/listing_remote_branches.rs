use crate::branches::checking_out_a_remote_branch::{
    repo_with_remote_fetching, repo_with_remote_topic, tip,
};

#[test]
fn lists_a_direct_remote_branch_whose_name_ends_in_head() {
    let ctx = repo_with_remote_topic("origin");
    let repo = ctx.repo();
    let commit = tip(&ctx, "feat");
    repo.reference("refs/remotes/origin/release/HEAD", commit, false, "fetch")
        .unwrap();

    let refs = ctx.list_refs().unwrap();

    let branch = refs
        .remote
        .iter()
        .find(|branch| branch.name == "origin/release/HEAD")
        .expect("the remote branch is listed");
    assert_eq!(branch.remote.as_deref(), Some("origin"));
}

#[test]
fn hides_the_head_alias_of_a_remote_with_a_slash_in_its_name() {
    let ctx = repo_with_remote_topic("my/fork");
    ctx.repo()
        .reference_symbolic(
            "refs/remotes/my/fork/HEAD",
            "refs/remotes/my/fork/topic",
            false,
            "clone",
        )
        .unwrap();

    let refs = ctx.list_refs().unwrap();

    let names: Vec<&str> = refs
        .remote
        .iter()
        .map(|branch| branch.name.as_str())
        .collect();
    assert_eq!(names, ["my/fork/topic"]);
}

#[test]
fn lists_a_symbolic_tracking_ref_outside_the_remote_head_slot() {
    let ctx = repo_with_remote_topic("origin");
    let repo = ctx.repo();
    repo.remote_with_fetch(
        "origin/release",
        "file:///elsewhere",
        "+refs/heads/*:refs/remotes/fork-cache/*",
    )
    .unwrap();
    repo.reference_symbolic(
        "refs/remotes/origin/release/HEAD",
        "refs/remotes/origin/topic",
        false,
        "fixture",
    )
    .unwrap();

    let refs = ctx.list_refs().unwrap();

    let branch = refs
        .remote
        .iter()
        .find(|branch| branch.name == "origin/release/HEAD")
        .expect("the symbolic tracking ref is listed");
    assert_eq!(branch.remote.as_deref(), Some("origin"));
}

#[test]
fn lists_a_symbolic_head_slot_another_remote_fetches_into() {
    let ctx = repo_with_remote_fetching(
        "origin",
        "+refs/heads/*:refs/remotes/cache/*",
        "refs/remotes/cache/topic",
    );
    ctx.repo()
        .reference_symbolic(
            "refs/remotes/cache/HEAD",
            "refs/remotes/cache/topic",
            false,
            "fixture",
        )
        .unwrap();

    let refs = ctx.list_refs().unwrap();

    let branch = refs
        .remote
        .iter()
        .find(|branch| branch.name == "cache/HEAD")
        .expect("the mapped tracking ref is listed");
    assert_eq!(branch.remote.as_deref(), Some("origin"));
}

#[test]
fn omits_a_dangling_symbolic_tracking_ref() {
    let ctx = repo_with_remote_topic("origin");
    ctx.repo()
        .reference_symbolic(
            "refs/remotes/origin/release/HEAD",
            "refs/remotes/origin/missing",
            false,
            "fixture",
        )
        .unwrap();

    let refs = ctx.list_refs().unwrap();

    let names: Vec<&str> = refs
        .remote
        .iter()
        .map(|branch| branch.name.as_str())
        .collect();
    assert_eq!(names, ["origin/topic"]);
}

/// The sidebar groups remote branches by this field, and the first "/" in the name
/// would put `my/fork/topic` under a remote called `my`.
#[test]
fn names_the_remote_of_each_remote_branch() {
    let ctx = repo_with_remote_topic("my/fork");

    let refs = ctx.list_refs().unwrap();

    let topic = refs
        .remote
        .iter()
        .find(|b| b.name == "my/fork/topic")
        .expect("the remote branch is listed");
    assert_eq!(topic.remote.as_deref(), Some("my/fork"));
    assert!(refs.local.iter().all(|b| b.remote.is_none()));
}

/// libgit2 reads a fetch destination written as `remotes/...` as `refs/remotes/...`.
#[test]
fn names_the_remote_of_a_fetch_destination_written_without_refs() {
    let ctx = repo_with_remote_fetching(
        "short",
        "+refs/heads/*:remotes/short/*",
        "refs/remotes/short/topic",
    );

    let refs = ctx.list_refs().unwrap();

    let topic = refs
        .remote
        .iter()
        .find(|b| b.name == "short/topic")
        .expect("the remote branch is listed");
    assert_eq!(topic.remote.as_deref(), Some("short"));
}

#[test]
fn names_no_remote_when_two_remotes_fetch_into_the_ref() {
    let ctx = repo_with_remote_topic("origin");
    ctx.repo()
        .remote_with_fetch(
            "mirror",
            "file:///elsewhere",
            "+refs/heads/*:refs/remotes/origin/*",
        )
        .unwrap();

    let refs = ctx.list_refs().unwrap();

    let topic = refs
        .remote
        .iter()
        .find(|b| b.name == "origin/topic")
        .expect("the remote branch is listed");
    assert_eq!(topic.remote, None);
}

#[test]
fn names_the_remote_when_another_remote_only_pushes_into_the_ref() {
    let ctx = repo_with_remote_topic("origin");
    ctx.repo().remote("backup", "file:///elsewhere").unwrap();
    ctx.repo()
        .remote_add_push("backup", "+refs/remotes/origin/*:refs/remotes/origin/*")
        .unwrap();

    let refs = ctx.list_refs().unwrap();

    let topic = refs
        .remote
        .iter()
        .find(|b| b.name == "origin/topic")
        .expect("the remote branch is listed");
    assert_eq!(topic.remote.as_deref(), Some("origin"));
}

#[test]
fn names_no_remote_for_a_ref_no_remote_fetches_into() {
    let ctx = repo_with_remote_topic("origin");
    let feat = tip(&ctx, "feat");
    ctx.repo()
        .reference("refs/remotes/gone/topic", feat, false, "fetch")
        .unwrap();

    let refs = ctx.list_refs().unwrap();

    let topic = refs
        .remote
        .iter()
        .find(|b| b.name == "gone/topic")
        .expect("the remote branch is listed");
    assert_eq!(topic.remote, None);
}
