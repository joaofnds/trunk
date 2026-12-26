use crate::graph::tests::shapes::{History, MAIN, Shape, UPSTREAM};

/// The mid-rebase shape: HEAD detached at a1 (parent r2), reachable from no ref.
///
/// Remote chain base -> r1 -> r2 (`refs/remotes/origin/main` + tag), local main
/// base -> m1 -> m2 -> m3 with newer timestamps so it sorts on top.
///
/// Stays repository-built rather than moving to a capture: the "Two kinds of
/// test" rule lists this test under set (b), and migrating it reaches
/// `just graph-capture`.
pub(super) fn build_detached_rebase_repo() -> Shape {
    let history = History::new();
    let upstream = history.on(UPSTREAM);
    let base = upstream.commit(1000, "base", ("b.txt", "b"), &[]);
    let r1 = upstream.commit(2000, "r1", ("r1.txt", "r1"), &[base]);
    let r2 = upstream.commit(3000, "r2", ("r2.txt", "r2"), &[r1]);
    let tagged = history.repo.find_object(r2, None).unwrap();
    history.repo.tag_lightweight("v1", &tagged, false).unwrap();
    drop(tagged);

    let main = history.on(MAIN);
    let m1 = main.commit(4000, "m1", ("m1.txt", "m1"), &[base]);
    let m2 = main.commit(5000, "m2", ("m2.txt", "m2"), &[m1]);
    main.commit(6000, "m3", ("m3.txt", "m3"), &[m2]);

    history.repo.set_head_detached(r2).unwrap();
    history
        .on("HEAD")
        .commit(7000, "a1", ("a1.txt", "a1"), &[r2]);

    history.finish()
}
