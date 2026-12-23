//! The repository shapes the commit-graph tests are built from.
//!
//! Shared by two readers. `tests/test_graph_capture.rs` builds each one and captures it into
//! `tests/rule-inputs/`, which the named-rule placement tests then read instead of building a
//! repository. `tests/test_graph.rs` still builds the ones whose subject is git2 itself — a
//! bare repository, a corrupted object store, a `statuses()` reading — where a capture would
//! record the answer rather than test it.
//!
//! Every shape pins its timestamps. The graph sorts with `TOPOLOGICAL | TIME`, so same-second
//! commits sort arbitrarily; an unpinned shape also cannot be captured, because two builds of
//! it produce different OIDs and the fidelity check has nothing stable to compare.

use std::path::Path;

use git2::Oid;
use trunk_lib::state::OpenRepos;

use crate::common::context::TestContext;

pub const MAIN: &str = "refs/heads/main";
pub const TOPIC: &str = "refs/heads/topic";
pub const UPSTREAM: &str = "refs/remotes/origin/main";

pub fn sig_at(secs: i64) -> git2::Signature<'static> {
    git2::Signature::new("T", "t@t.com", &git2::Time::new(secs, 0)).expect("build a signature")
}

/// A repository written one commit at a time, with HEAD on `main` from the start.
pub struct History {
    dir: tempfile::TempDir,
    pub repo: git2::Repository,
}

impl History {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let repo = git2::Repository::init(dir.path()).unwrap();
        let mut cfg = repo.config().unwrap();
        cfg.set_str("user.name", "T").unwrap();
        cfg.set_str("user.email", "t@t.com").unwrap();
        repo.set_head(MAIN).unwrap();

        Self { dir, repo }
    }

    pub const fn on<'a>(&'a self, refname: &'a str) -> Branch<'a> {
        Branch {
            repo: &self.repo,
            refname,
        }
    }

    pub fn write(&self, file: &str, content: &str) {
        std::fs::write(self.dir.path().join(file), content).unwrap();
    }

    pub fn stage(&self, file: &str, content: &str) {
        stage(&self.repo, file, content);
    }

    pub fn stash(&mut self, secs: i64, message: &str) -> Oid {
        self.repo.stash_save(&sig_at(secs), message, None).unwrap()
    }

    pub fn checkout_main(&self) {
        self.repo.set_head(MAIN).unwrap();
        self.checkout_head();
    }

    pub fn checkout_detached(&self, commit: Oid) {
        self.repo.set_head_detached(commit).unwrap();
        self.checkout_head();
    }

    pub fn reset_hard(&self, commit: Oid) {
        let commit = self.repo.find_object(commit, None).unwrap();
        self.repo
            .reset(&commit, git2::ResetType::Hard, None)
            .unwrap();
    }

    fn checkout_head(&self) {
        self.repo
            .checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .unwrap();
    }

    pub fn track_origin_main(&self) {
        let mut cfg = self.repo.config().unwrap();
        cfg.set_str("remote.origin.url", "file:///nonexistent")
            .unwrap();
        cfg.set_str("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*")
            .unwrap();
        cfg.set_str("branch.main.remote", "origin").unwrap();
        cfg.set_str("branch.main.merge", MAIN).unwrap();
    }

    pub fn into_context(self) -> TestContext {
        drop(self.repo);
        let path = self.dir.path().display().to_string();
        let state_map = OpenRepos::from_iter([(path.clone(), self.dir.path().to_path_buf())]);

        TestContext::from_parts(self.dir, path, state_map)
    }
}

/// The ref a commit lands on, which need not be the one HEAD names.
pub struct Branch<'a> {
    pub repo: &'a git2::Repository,
    pub refname: &'a str,
}

impl Branch<'_> {
    /// Commit everything in the index with `file` added to it.
    pub fn commit(
        &self,
        secs: i64,
        summary: &str,
        (file, content): (&str, &str),
        parents: &[Oid],
    ) -> Oid {
        let tree = stage(self.repo, file, content).write_tree().unwrap();
        let tree = self.repo.find_tree(tree).unwrap();
        let sig = sig_at(secs);
        let parents: Vec<_> = parents
            .iter()
            .map(|parent| self.repo.find_commit(*parent).unwrap())
            .collect();

        self.repo
            .commit(
                Some(self.refname),
                &sig,
                &sig,
                summary,
                &tree,
                &parents.iter().collect::<Vec<_>>(),
            )
            .unwrap()
    }
}

fn stage(repo: &git2::Repository, file: &str, content: &str) -> git2::Index {
    std::fs::write(repo.workdir().unwrap().join(file), content).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(file)).unwrap();
    index.write().unwrap();

    index
}

/// `BranchA` is merged back, freeing its column, and `BranchB` forks later off `Main-2`.
/// `Main-3` keeps `BranchB` off HEAD's tip: a branch sitting directly on the tip is a linear
/// continuation of it and takes the HEAD lane, which would leave nothing to place.
pub fn freed_column_reuse_repo() -> TestContext {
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

    history.into_context()
}

/// A merge commit whose parents are one commit each side of a root: `main` C0 -> C1, `feature`
/// C0 -> F1, merged as M on `main`.
pub fn merge_two_parents_repo() -> TestContext {
    let history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    let c1 = main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    let f1 = history
        .on("refs/heads/feature")
        .commit(3000, "F1", ("feat.txt", "feat"), &[c0]);
    main.commit(4000, "M", ("merge.txt", "merge"), &[c1, f1]);

    history.into_context()
}

/// Two branches off one root, merged back: Root -> A1 on `main`, Root -> B1 on `branch-b`,
/// Merge-AB on `main`. The shape pinned every commit to the *same* second, which is the
/// arbitrary tie-break `.boris/CONTEXT.md` §Fixture repository rules out.
pub fn criss_cross_merge_repo() -> TestContext {
    let history = History::new();
    let main = history.on(MAIN);
    let root = main.commit(1000, "Root", ("root.txt", "root"), &[]);
    let a1 = main.commit(2000, "A1", ("a1.txt", "a1"), &[root]);
    let b1 = history
        .on("refs/heads/branch-b")
        .commit(3000, "B1", ("b1.txt", "b1"), &[root]);
    main.commit(4000, "Merge-AB", ("merge_ab.txt", "merge_ab"), &[a1, b1]);

    history.into_context()
}

/// A root, a commit on `main`, and `branches` as siblings off the root, all merged at once.
/// `octopus_merge_compact` and `octopus_no_column_zero_theft` differ only in how many.
fn octopus_repo(branches: &[&str]) -> TestContext {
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

    history.into_context()
}

pub fn octopus_three_branches_repo() -> TestContext {
    octopus_repo(&["a", "b", "c"])
}

pub fn octopus_two_branches_repo() -> TestContext {
    octopus_repo(&["a", "b"])
}

/// `main` runs C0 -> C1 -> C2; `topic` diverges from C1 with B0. Timestamps follow creation
/// order — the shape was built with `Signature::now`, which put every commit in one second and
/// left the `TOPOLOGICAL | TIME` sort resolving by tie-break.
pub fn branch_fork_repo() -> TestContext {
    let history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    let c1 = main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    main.commit(3000, "C2", ("f2.txt", "f2"), &[c1]);
    history
        .on(TOPIC)
        .commit(4000, "B0", ("b0.txt", "b0"), &[c1]);

    history.into_context()
}

/// `main` at `base2`, with `later` one commit beyond it on the same first-parent line and no
/// tracking configuration — so the continuation holds the HEAD lane under its own colour.
pub fn non_upstream_continuation_repo() -> TestContext {
    let history = History::new();
    let base2 = two_base_commits(&history);
    history
        .on("refs/heads/later")
        .commit(3000, "later1", ("f.txt", "3"), &[base2]);
    history.checkout_main();

    history.into_context()
}

/// `base1` -> `base2` on `main`, returning `base2`.
pub fn two_base_commits(history: &History) -> Oid {
    let main = history.on(MAIN);
    let base1 = main.commit(1000, "base1", ("f.txt", "1"), &[]);

    main.commit(2000, "base2", ("f.txt", "2"), &[base1])
}

/// The same shape with a tracked file modified, so `worktree_dirty` is true.
pub fn non_upstream_continuation_dirty_repo() -> TestContext {
    let ctx = non_upstream_continuation_repo();
    std::fs::write(ctx.repo_path().join("f.txt"), "dirty").unwrap();
    ctx
}

/// `main` with one commit, `feature` one commit off it, merged back into `main`.
pub fn merge_feature_repo() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .merge("feature")
        .build()
}

/// `Add notes` -> `Add app` on main, with a stash on the tip whose committer time predates
/// both. Mirrors QA fixture 15. The tree is left clean, so the stash is inline-eligible.
pub fn backdated_stash_repo() -> TestContext {
    let mut history = History::new();
    add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stashed");
    history.stash(1_699_913_600, "backdated");

    history.into_context()
}

/// `Add notes` -> `Add app` on `main`, returning `Add notes`.
fn add_notes_and_app(history: &History) -> Oid {
    let main = history.on(MAIN);
    let notes = main.commit(1_700_000_000, "Add notes", ("notes.txt", "notes v1"), &[]);
    main.commit(1_700_086_400, "Add app", ("app.txt", "app v1"), &[notes]);

    notes
}

/// The backdated shape with a lightweight tag on the stash commit, so the stash is reachable
/// from `refs/tags` as well as from `refs/stash`.
pub fn tagged_stash_repo() -> TestContext {
    let ctx = backdated_stash_repo();
    {
        let repo = ctx.repo();
        let stash_oid = repo.refname_to_id("refs/stash").unwrap();
        let stash_obj = repo.find_object(stash_oid, None).unwrap();
        repo.tag_lightweight("keep", &stash_obj, false).unwrap();
    }
    ctx
}

/// Stash B taken while HEAD is detached on stash A, so `B^ == A`. B is timestamped *before*
/// A: under a time-ordered merge the newer parent sorts above its child, which is the
/// inversion the topological walk has to rule out.
///
/// The detach is load-bearing. It puts A in the head chain, so A's column is reserved before
/// B is placed.
pub fn stash_on_stash_repo() -> TestContext {
    let mut history = History::new();
    add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stash A");
    let a = history.stash(1_700_259_200, "stash A");

    history.checkout_detached(a);
    history.write("notes.txt", "notes v3 \u{2014} stash B");
    let b = history.stash(1_700_172_800, "stash B");

    assert_eq!(
        history.repo.find_commit(b).unwrap().parent_id(0).unwrap(),
        a,
        "fixture is wrong: B's first parent must be stash A"
    );
    history.into_context()
}

/// Two stashes on the same parent, both timestamped before it.
pub fn two_backdated_stashes_repo() -> TestContext {
    let mut history = History::new();
    add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stashed");
    history.stash(1_699_827_200, "older backdated");
    history.write("app.txt", "app v2 \u{2014} stashed");
    history.stash(1_699_913_600, "newer backdated");

    history.into_context()
}

/// QA fixture 12's shape: the stash's parent is dropped from every ref by `reset --hard`, so
/// the only thing still pointing at it is the stash itself.
pub fn orphan_stash_repo() -> TestContext {
    let mut history = History::new();
    let notes = add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stashed");
    history.stash(1_700_864_000, "half-finished notes");
    history.reset_hard(notes);

    history.into_context()
}

/// C0 -> C1 -> C2 on `main`, with one stash on the tip. The builder pins its own clock.
pub fn stash_on_head_tip_repo() -> TestContext {
    TestContext::builder()
        .with_file("f0.txt", "f0")
        .with_commit("C0")
        .with_file("f1.txt", "f1")
        .with_commit("C1")
        .with_file("f2.txt", "f2")
        .with_commit("C2")
        .with_stash(Some("test stash"))
        .build()
}

/// C0 -> C1 on `main` with two stashes on C1, the HEAD tip.
pub fn two_stashes_one_parent_repo() -> TestContext {
    let mut history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    history.stage("s1.txt", "stash1");
    history.stash(3000, "stash-1");
    history.stage("s2.txt", "stash2");
    history.stash(4000, "stash-2");

    history.into_context()
}

/// A stash whose parent is mid-chain: HEAD is detached at C1 while C2 occupies column 0
/// between the stash and C1.
pub fn stash_on_mid_chain_repo() -> TestContext {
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

    history.into_context()
}

/// A stash on the HEAD tip with a topic branch off C0 holding another column.
pub fn stash_with_topic_branch_repo() -> TestContext {
    let mut history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    history
        .on(TOPIC)
        .commit(3000, "Topic", ("topic.txt", "topic"), &[c0]);
    history.stage("dirty.txt", "dirty");
    history.stash(4000, "test stash");

    history.into_context()
}

/// `main` at `base2`, `origin/main` three commits ahead on the same line.
pub fn behind_upstream_repo() -> TestContext {
    let history = History::new();
    behind_upstream(&history);
    history.checkout_main();

    history.into_context()
}

/// The commits of the behind-upstream shape, returning `base2`, the tip of `main`.
pub fn behind_upstream(history: &History) -> Oid {
    history.track_origin_main();
    let base2 = two_base_commits(history);
    let upstream = history.on(UPSTREAM);
    let up3 = upstream.commit(3000, "up3", ("f.txt", "3"), &[base2]);
    let up4 = upstream.commit(4000, "up4", ("f.txt", "4"), &[up3]);
    upstream.commit(5000, "up5", ("f.txt", "5"), &[up4]);

    base2
}

/// The same shape with a tracked file modified, so `worktree_dirty` is true.
pub fn behind_upstream_dirty_repo() -> TestContext {
    let ctx = behind_upstream_repo();
    std::fs::write(ctx.repo_path().join("f.txt"), "dirty").unwrap();
    ctx
}

/// The behind-upstream shape with a stash parented on the upstream tip itself: taken with
/// HEAD detached on `up5`, so `refs/stash^` is the topmost extension row, then `main`
/// checked back out and the worktree left clean.
pub fn stash_on_upstream_extension_tip_repo() -> TestContext {
    let mut history = History::new();
    behind_upstream(&history);
    let up5 = history.repo.refname_to_id(UPSTREAM).unwrap();
    history.checkout_detached(up5);
    history.write("f.txt", "half-finished");
    history.stash(9000, "on the upstream tip");
    history.checkout_main();

    history.into_context()
}

/// The behind-upstream shape with a stash taken on top, so the unpulled chain owns lane 0
/// while the stash needs a column.
pub fn stash_under_extended_head_lane_repo() -> TestContext {
    let mut history = History::new();
    behind_upstream(&history);
    history.checkout_main();
    history.write("f.txt", "half-finished");
    history.stash(9000, "half-finished");

    history.into_context()
}

/// C0 -> C1 -> C2 -> "Add stash marker" (HEAD tip) with one stash on the marker.
/// `with_stash` reverts the worktree, so the fixture arrives clean. The committed `.gitignore`
/// is what lets a test distinguish `dirty_status_options()` from `statuses(None)`.
pub fn stash_on_tip_with_ignore_repo() -> TestContext {
    TestContext::builder()
        .with_file(".gitignore", "ignored.txt\n")
        .with_commit("Add ignore rules")
        .with_file("f0.txt", "f0")
        .with_commit("C0")
        .with_file("f1.txt", "f1")
        .with_commit("C1")
        .with_file("f2.txt", "f2")
        .with_commit("C2")
        .with_stash(Some("test stash"))
        .build()
}

/// The same shape with a tracked file modified, so `worktree_dirty` is true.
pub fn stash_on_tip_dirty_tracked_repo() -> TestContext {
    let ctx = stash_on_tip_with_ignore_repo();
    std::fs::write(ctx.repo_path().join("f2.txt"), "modified").unwrap();
    ctx
}

/// Dirty by an untracked file alone.
pub fn stash_on_tip_untracked_repo() -> TestContext {
    let ctx = stash_on_tip_with_ignore_repo();
    std::fs::write(ctx.repo_path().join("untracked.txt"), "u").unwrap();
    ctx
}

/// Dirty by a staged addition alone.
pub fn stash_on_tip_staged_repo() -> TestContext {
    let ctx = stash_on_tip_with_ignore_repo();
    std::fs::write(ctx.repo_path().join("staged.txt"), "s").unwrap();
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("staged.txt")).unwrap();
    index.write().unwrap();
    drop(index);
    drop(repo);
    ctx
}

/// `C0 -> C1` on main with `C0 -> T1` on topic, plus one stash on the main tip. `t1_secs`
/// places T1 above or below C1, which is what decides how far the dirtiness churn reaches.
/// The tree is left clean.
pub fn topic_and_stash_repo(t1_secs: i64) -> TestContext {
    let mut history = History::new();
    let main = history.on(MAIN);
    let c0 = main.commit(1000, "C0", ("f0.txt", "f0"), &[]);
    history
        .on(TOPIC)
        .commit(t1_secs, "T1", ("topic.txt", "topic"), &[c0]);
    main.commit(2000, "C1", ("f1.txt", "f1"), &[c0]);
    history.write("f1.txt", "to be stashed");
    history.stash(4000, "test stash");

    history.into_context()
}

/// The topic-below-C1 shape, left clean.
pub fn topic_below_clean_repo() -> TestContext {
    topic_and_stash_repo(1500)
}

/// The same shape with the worktree dirtied, which costs the stash its inline lane.
pub fn topic_below_dirty_repo() -> TestContext {
    let ctx = topic_and_stash_repo(1500);
    std::fs::write(ctx.repo_path().join("f1.txt"), "dirty").unwrap();
    ctx
}
