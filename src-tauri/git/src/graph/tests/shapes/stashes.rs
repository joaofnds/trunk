use super::{History, MAIN, Shape, TOPIC, opened};
use crate::test_repo::RepositoryBuilder;

pub(crate) fn stash_on_head_tip_repo() -> Shape {
    let directory = RepositoryBuilder::new()
        .with_file("f0.txt", "f0")
        .with_commit("C0")
        .with_file("f1.txt", "f1")
        .with_commit("C1")
        .with_file("f2.txt", "f2")
        .with_commit("C2")
        .with_stash(Some("test stash"))
        .build();

    opened(directory)
}

pub(crate) fn two_stashes_one_parent_repo() -> Shape {
    let mut history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    history.stage("s1.txt", "stash1");
    history.stash(3000, "stash-1");
    history.stage("s2.txt", "stash2");
    history.stash(4000, "stash-2");

    history.finish()
}

/// A stash whose parent is mid-chain: HEAD is detached at C1 while C2 occupies column 0
/// between the stash and C1.
pub(crate) fn stash_on_mid_chain_repo() -> Shape {
    let mut history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    let c1 = main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    main.commit(3000, "C2", ("f2.txt", "f2"), &[c1]);
    history.checkout_main();

    history.checkout_detached(c1);
    history.stage("dirty.txt", "dirty");
    history.stash(4000, "test stash on C1");
    history.repo.set_head(MAIN).unwrap();

    history.finish()
}

pub(crate) fn stash_with_topic_branch_repo() -> Shape {
    let mut history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    history
        .on(TOPIC)
        .commit(3000, "Topic", ("topic.txt", "topic"), &[c0]);
    history.stage("dirty.txt", "dirty");
    history.stash(4000, "test stash");

    history.finish()
}

/// C0 -> C1 -> C2 -> "Add stash marker" (HEAD tip) with one stash on the marker.
/// `with_stash` reverts the worktree, so the fixture arrives clean. The committed `.gitignore`
/// is what lets a test distinguish `dirty_status_options()` from `statuses(None)`.
pub(crate) fn stash_on_tip_with_ignore_repo() -> Shape {
    let directory = RepositoryBuilder::new()
        .with_file(".gitignore", "ignored.txt\n")
        .with_commit("Add ignore rules")
        .with_file("f0.txt", "f0")
        .with_commit("C0")
        .with_file("f1.txt", "f1")
        .with_commit("C1")
        .with_file("f2.txt", "f2")
        .with_commit("C2")
        .with_stash(Some("test stash"))
        .build();

    opened(directory)
}

pub(crate) fn stash_on_tip_dirty_tracked_repo() -> Shape {
    let (directory, repo) = stash_on_tip_with_ignore_repo();
    std::fs::write(directory.path().join("f2.txt"), "modified").unwrap();

    (directory, repo)
}

pub(crate) fn stash_on_tip_untracked_repo() -> Shape {
    let (directory, repo) = stash_on_tip_with_ignore_repo();
    std::fs::write(directory.path().join("untracked.txt"), "u").unwrap();

    (directory, repo)
}

pub(crate) fn stash_on_tip_staged_repo() -> Shape {
    let (directory, repo) = stash_on_tip_with_ignore_repo();
    std::fs::write(directory.path().join("staged.txt"), "s").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("staged.txt")).unwrap();
    index.write().unwrap();

    (directory, repo)
}

/// `C0 -> C1` on main with `C0 -> T1` on topic, plus one stash on the main tip. `t1_secs`
/// places T1 above or below C1, which is what decides how far the dirtiness churn reaches.
/// The tree is left clean.
pub(crate) fn topic_and_stash_repo(t1_secs: i64) -> Shape {
    let mut history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    history
        .on(TOPIC)
        .commit(t1_secs, "T1", ("topic.txt", "topic"), &[c0]);
    main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    history.write("f1.txt", "to be stashed");
    history.stash(4000, "test stash");

    history.finish()
}

pub(crate) fn topic_below_clean_repo() -> Shape {
    topic_and_stash_repo(1500)
}

pub(crate) fn topic_below_dirty_repo() -> Shape {
    let (directory, repo) = topic_and_stash_repo(1500);
    std::fs::write(directory.path().join("f1.txt"), "dirty").unwrap();

    (directory, repo)
}
