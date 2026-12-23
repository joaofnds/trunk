use super::{History, MAIN, Shape, TOPIC, opened};
use crate::test_repo::RepositoryBuilder;

/// `BranchA` is merged back, freeing its column, and `BranchB` forks later off `Main-2`.
/// `Main-3` keeps `BranchB` off HEAD's tip: a branch sitting directly on the tip is a linear
/// continuation of it and takes the HEAD lane, which would leave nothing to place.
pub(crate) fn freed_column_reuse_repo() -> Shape {
    let history = History::new();
    let main = history.on(MAIN);
    let root = main.commit(1000, "Root", ("root.txt", "root"), &[]);
    let main1 = main.commit(2000, "Main-1", ("main1.txt", "main1"), &[root]);
    let branch_a =
        history
            .on("refs/heads/branch-a")
            .commit(3000, "BranchA", ("a.txt", "a"), &[root]);
    let merge = main.commit(
        4000,
        "Merge-A",
        ("merge_a.txt", "merge_a"),
        &[main1, branch_a],
    );
    let main2 = main.commit(5000, "Main-2", ("main2.txt", "main2"), &[merge]);
    history
        .on("refs/heads/branch-b")
        .commit(6000, "BranchB", ("b.txt", "b"), &[main2]);
    main.commit(7000, "Main-3", ("main3.txt", "main3"), &[main2]);

    history.finish()
}

/// A merge commit whose parents are one commit each side of a root: `main` C0 -> C1, `feature`
/// C0 -> F1, merged as M on `main`.
pub(crate) fn merge_two_parents_repo() -> Shape {
    let history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    let c1 = main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    let f1 = history
        .on("refs/heads/feature")
        .commit(3000, "F1", ("feat.txt", "feat"), &[c0]);
    main.commit(4000, "M", ("merge.txt", "merge"), &[c1, f1]);

    history.finish()
}

/// Two branches off one root, merged back: Root -> A1 on `main`, Root -> B1 on `branch-b`,
/// Merge-AB on `main`. The shape pinned every commit to the *same* second, which is the
/// arbitrary tie-break `.boris/CONTEXT.md` §Fixture repository rules out.
pub(crate) fn criss_cross_merge_repo() -> Shape {
    let history = History::new();
    let main = history.on(MAIN);
    let root = main.commit(1000, "Root", ("root.txt", "root"), &[]);
    let a1 = main.commit(2000, "A1", ("a1.txt", "a1"), &[root]);
    let b1 = history
        .on("refs/heads/branch-b")
        .commit(3000, "B1", ("b1.txt", "b1"), &[root]);
    main.commit(4000, "Merge-AB", ("merge_ab.txt", "merge_ab"), &[a1, b1]);

    history.finish()
}

/// A root, a commit on `main`, and `branches` as siblings off the root, all merged at once.
/// `octopus_merge_compact` and `octopus_no_column_zero_theft` differ only in how many.
fn octopus_repo(branches: &[&str]) -> Shape {
    let history = History::new();
    let main = history.on(MAIN);
    let root = main.commit(1000, "Root", ("root.txt", "root"), &[]);
    let mut parents = vec![main.commit(2000, "Main-1", ("main1.txt", "main1"), &[root])];

    let mut secs = 3000;
    for letter in branches {
        let refname = format!("refs/heads/branch-{letter}");
        let summary = format!("B{}", letter.to_uppercase());
        let file = format!("{letter}.txt");
        parents.push(
            history
                .on(&refname)
                .commit(secs, &summary, (&file, letter), &[root]),
        );
        secs += 1000;
    }
    main.commit(secs, "Octopus", ("octopus.txt", "octopus"), &parents);

    history.finish()
}

pub(crate) fn octopus_three_branches_repo() -> Shape {
    octopus_repo(&["a", "b", "c"])
}

pub(crate) fn octopus_two_branches_repo() -> Shape {
    octopus_repo(&["a", "b"])
}

/// `main` runs C0 -> C1 -> C2; `topic` diverges from C1 with B0. Timestamps follow creation
/// order — the shape was built with `Signature::now`, which put every commit in one second and
/// left the `TOPOLOGICAL | TIME` sort resolving by tie-break.
pub(crate) fn branch_fork_repo() -> Shape {
    let history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    let c1 = main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    main.commit(3000, "C2", ("f2.txt", "f2"), &[c1]);
    history
        .on(TOPIC)
        .commit(4000, "B0", ("b0.txt", "b0"), &[c1]);

    history.finish()
}

/// `main` with one commit, `feature` one commit off it, merged back into `main`.
pub(crate) fn merge_feature_repo() -> Shape {
    let directory = RepositoryBuilder::new()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .merge("feature")
        .build();

    opened(directory)
}
