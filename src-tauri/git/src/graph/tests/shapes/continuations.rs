//! Histories a branch or an upstream continues past HEAD.

use git2::Oid;

use super::{History, MAIN, Shape, UPSTREAM};

/// `main` at `base2`, with `later` one commit beyond it on the same first-parent line and no
/// tracking configuration — so the continuation holds the HEAD lane under its own colour.
pub(crate) fn non_upstream_continuation_repo() -> Shape {
    let history = History::new();
    let base2 = two_base_commits(&history);
    history
        .on("refs/heads/later")
        .commit(3000, "later1", ("f.txt", "3"), &[base2]);
    history.checkout_main();

    history.finish()
}

/// `base1` -> `base2` on `main`, returning `base2`.
pub(crate) fn two_base_commits(history: &History) -> Oid {
    let main = history.on(MAIN);
    let base1 = main.commit(1000, "base1", ("f.txt", "1"), &[]);

    main.commit(2000, "base2", ("f.txt", "2"), &[base1])
}

/// The same shape with a tracked file modified, so `worktree_dirty` is true.
pub(crate) fn non_upstream_continuation_dirty_repo() -> Shape {
    let (directory, repo) = non_upstream_continuation_repo();
    std::fs::write(directory.path().join("f.txt"), "dirty").unwrap();

    (directory, repo)
}

/// `main` at `base2`, `origin/main` three commits ahead on the same line.
pub(crate) fn behind_upstream_repo() -> Shape {
    let history = History::new();
    behind_upstream(&history);
    history.checkout_main();

    history.finish()
}

/// The commits of the behind-upstream shape, returning `base2`, the tip of `main`.
pub(crate) fn behind_upstream(history: &History) -> Oid {
    history.track_origin_main();
    let base2 = two_base_commits(history);
    let upstream = history.on(UPSTREAM);
    let up3 = upstream.commit(3000, "up3", ("f.txt", "3"), &[base2]);
    let up4 = upstream.commit(4000, "up4", ("f.txt", "4"), &[up3]);
    upstream.commit(5000, "up5", ("f.txt", "5"), &[up4]);

    base2
}

/// The same shape with a tracked file modified, so `worktree_dirty` is true.
pub(crate) fn behind_upstream_dirty_repo() -> Shape {
    let (directory, repo) = behind_upstream_repo();
    std::fs::write(directory.path().join("f.txt"), "dirty").unwrap();

    (directory, repo)
}

/// The behind-upstream shape with a stash parented on the upstream tip itself: taken with
/// HEAD detached on `up5`, so `refs/stash^` is the topmost extension row, then `main`
/// checked back out and the worktree left clean.
pub(crate) fn stash_on_upstream_extension_tip_repo() -> Shape {
    let mut history = History::new();
    behind_upstream(&history);
    let up5 = history.repo.refname_to_id(UPSTREAM).unwrap();
    history.checkout_detached(up5);
    history.write("f.txt", "half-finished");
    history.stash(9000, "on the upstream tip");
    history.checkout_main();

    history.finish()
}

/// The behind-upstream shape with a stash taken on top, so the unpulled chain owns lane 0
/// while the stash needs a column.
pub(crate) fn stash_under_extended_head_lane_repo() -> Shape {
    let mut history = History::new();
    behind_upstream(&history);
    history.checkout_main();
    history.write("f.txt", "half-finished");
    history.stash(9000, "half-finished");

    history.finish()
}
