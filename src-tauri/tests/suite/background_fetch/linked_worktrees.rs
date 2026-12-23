use git2::{Oid, Repository};
use serde_json::{Value, json};
use std::path::PathBuf;
use trunk_git::test_repo::by;
use trunk_lib::watcher::RepoChanged;

use crate::background_fetch::fixtures::graph::{has_ref, has_stash, head_oid};
use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

/// A clone and a worktree linked to it, which share their refs.
struct Worktrees {
    clone: RemoteFixture,
    linked: PathBuf,
    _directory: tempfile::TempDir,
}

impl Worktrees {
    fn new() -> Self {
        let clone = RemoteFixture::new();
        let directory = tempfile::tempdir().unwrap();
        let linked = directory.path().join("linked");
        let repo = clone.clone();
        let topic = repo
            .reference("refs/heads/topic", clone.existing, false, "fixture")
            .unwrap();
        repo.worktree(
            "linked",
            &linked,
            Some(git2::WorktreeAddOptions::new().reference(Some(&topic))),
        )
        .unwrap();
        Self {
            clone,
            linked,
            _directory: directory,
        }
    }

    fn opened(&self) -> Harness {
        let mut harness = Harness::setup();
        harness.open(self.clone.clone.path());
        harness.open(&self.linked);
        harness
    }

    fn linked(&self) -> Repository {
        Repository::open(&self.linked).unwrap()
    }
}

mod when_one_worktree_fetches_an_update_to_a_shared_ref {
    use super::*;

    fn told_of(path: &str, graph: &Value) -> RepoChanged {
        RepoChanged {
            repo: path.to_owned(),
            paths: Vec::new(),
            graph_revision: graph["revision"].as_u64(),
            refs_only: true,
            command_completed: false,
        }
    }

    #[test]
    fn both_worktrees_are_told_once() {
        let worktrees = Worktrees::new();
        let harness = worktrees.opened();
        let clone = worktrees.clone.clone.path();
        worktrees.clone.advance_main();

        harness.fetch(clone);

        let mut changes = harness.changes();
        changes.sort_unstable_by(|a, b| a.repo.cmp(&b.repo));
        let mut told = [
            told_of(worktrees.clone.path(), &harness.graph(clone)),
            told_of(
                worktrees.linked.to_str().unwrap(),
                &harness.graph(&worktrees.linked),
            ),
        ];
        told.sort_unstable_by(|a, b| a.repo.cmp(&b.repo));
        assert_eq!(changes, told);
        assert!(harness.reconcile(clone).is_none());
        assert!(harness.reconcile(&worktrees.linked).is_none());
    }

    #[test]
    fn each_graph_keeps_its_own_head() {
        let worktrees = Worktrees::new();
        let harness = worktrees.opened();
        let clone = worktrees.clone.clone.path();
        worktrees.clone.advance_main();

        harness.fetch(clone);

        assert_eq!(
            head_oid(&harness.graph(clone)),
            worktrees.clone.root.to_string()
        );
        assert_eq!(
            head_oid(&harness.graph(&worktrees.linked)),
            worktrees.clone.existing.to_string()
        );
    }

    #[test]
    fn each_graph_keeps_its_own_hidden_refs() {
        let hidden = "refs/remotes/origin/other";
        let worktrees = Worktrees::new();
        let harness = worktrees.opened();
        let clone = worktrees.clone.clone.path();
        harness
            .invoke(
                "set_ref_visibility",
                json!({
                    "path": worktrees.clone.path(),
                    "visibility": { "hiddenRefs": [hidden], "hiddenStashes": [] },
                    "loaded": 0,
                }),
            )
            .unwrap();
        worktrees.clone.advance_main();

        harness.fetch(clone);

        assert!(!has_ref(&harness.graph(clone), hidden));
        assert!(has_ref(&harness.graph(&worktrees.linked), hidden));
    }

    #[test]
    fn each_graph_is_laid_out_for_its_own_changes() {
        let worktrees = Worktrees::new();
        let stash = stash_a_change(&worktrees.clone);
        std::fs::write(worktrees.linked.join("README.md"), "unsaved change").unwrap();
        let harness = worktrees.opened();
        let clone = worktrees.clone.clone.path();
        worktrees.clone.advance_main();

        harness.fetch(clone);

        let clean = harness.graph(clone);
        let dirty = harness.graph(&worktrees.linked);
        assert!(has_stash(&clean, stash));
        assert!(has_stash(&dirty, stash));
        assert_eq!(
            clean["commits"],
            laid_out(&mut worktrees.clone.clone())["commits"]
        );
        assert_eq!(
            dirty["commits"],
            laid_out(&mut worktrees.linked())["commits"]
        );
    }

    fn stash_a_change(clone: &RemoteFixture) -> Oid {
        std::fs::write(clone.clone.path().join("README.md"), "saved change").unwrap();
        clone
            .clone()
            .stash_save(&by("T", 1_700_100_000), "Saved change", None)
            .unwrap()
    }

    fn laid_out(repo: &mut Repository) -> Value {
        let visibility = trunk_git::graph_input::RefVisibility::default();
        let snapshot = trunk_git::graph::snapshot(repo, &visibility).unwrap();
        serde_json::to_value(snapshot).unwrap()
    }
}

mod when_origin_is_fetched_into_a_ref_private_to_each_worktree {
    use super::*;

    const PRIVATE_REF: &str = "refs/worktree/from-origin";

    fn worktrees() -> Worktrees {
        let worktrees = Worktrees::new();
        worktrees
            .clone
            .clone()
            .config()
            .unwrap()
            .set_str(
                "remote.origin.fetch",
                &format!("+refs/heads/main:{PRIVATE_REF}"),
            )
            .unwrap();
        worktrees
    }

    fn private_ref(repo: &Repository) -> Option<Oid> {
        repo.refname_to_id(PRIVATE_REF).ok()
    }

    fn fetch_head(repo: &Repository) -> String {
        std::fs::read_to_string(repo.path().join("FETCH_HEAD")).unwrap()
    }

    #[test]
    fn a_fetch_leaves_the_other_worktree_alone() {
        let worktrees = worktrees();
        let harness = worktrees.opened();
        let update = worktrees.clone.advance_main();

        let report = harness.fetch(worktrees.clone.clone.path());

        assert_eq!(report["outcome"], "changed");
        assert_eq!(private_ref(&worktrees.clone.clone()), Some(update));
        assert_eq!(private_ref(&worktrees.linked()), None);
        assert!(fetch_head(&worktrees.clone.clone()).contains(&update.to_string()));
    }

    #[test]
    fn the_other_worktree_fetches_its_own_copy() {
        let worktrees = worktrees();
        let harness = worktrees.opened();
        let update = worktrees.clone.advance_main();
        harness.fetch(worktrees.clone.clone.path());
        let first = fetch_head(&worktrees.clone.clone());

        let report = harness.fetch(&worktrees.linked);

        assert_eq!(report["outcome"], "changed");
        assert_eq!(private_ref(&worktrees.linked()), Some(update));
        assert!(fetch_head(&worktrees.linked()).contains(&update.to_string()));
        assert_eq!(fetch_head(&worktrees.clone.clone()), first);
    }
}
