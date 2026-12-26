mod shared_refs;
mod worktrees;

use serde_json::json;

use crate::background_fetch::fixtures::graph::{has_ref, has_stash, head_oid};
use worktrees::Worktrees;

mod when_one_worktree_fetches_an_update_to_a_shared_ref {
    use super::shared_refs::{laid_out, stash_a_change, told_of};
    use super::*;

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
                worktrees.linked.to_str().unwrap().into(),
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
}

mod when_origin_is_fetched_into_a_ref_private_to_each_worktree {
    use super::worktrees::{private_ref, worktrees_with_a_private_ref};

    #[test]
    fn a_fetch_leaves_the_other_worktree_alone() {
        let worktrees = worktrees_with_a_private_ref();
        let harness = worktrees.opened();
        let update = worktrees.clone.advance_main();

        let report = harness.fetch(worktrees.clone.clone.path());

        assert_eq!(report["outcome"], "changed");
        assert_eq!(private_ref(&worktrees.clone.clone()), Some(update));
        assert_eq!(private_ref(&worktrees.linked()), None);
    }

    #[test]
    fn the_other_worktree_fetches_its_own_copy() {
        let worktrees = worktrees_with_a_private_ref();
        let harness = worktrees.opened();
        let update = worktrees.clone.advance_main();
        harness.fetch(worktrees.clone.clone.path());

        let report = harness.fetch(&worktrees.linked);

        assert_eq!(report["outcome"], "changed");
        assert_eq!(private_ref(&worktrees.linked()), Some(update));
    }
}
