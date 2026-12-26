use git2::Repository;

use crate::graph::tests::history::generated_history;
use crate::graph::{CommitMemo, capture, capture_remembering};
use crate::graph_input::{CapturedGraph, GraphSource};

fn committed(source: &GraphSource) -> String {
    serde_json::to_string(&CapturedGraph::from_source(source)).unwrap()
}

pub(super) fn fresh_capture(repo: &mut Repository) -> String {
    committed(&capture(repo).unwrap())
}

pub(super) fn remembering(repo: &mut Repository, memo: &CommitMemo) -> String {
    committed(&capture_remembering(repo, memo).unwrap())
}

pub(super) fn assert_recapture_matches_a_fresh_one(
    prepare: impl Fn(&mut Repository),
    history_move: impl Fn(&mut Repository),
) {
    for seed in 1..=10 {
        let (_directory, mut repo) = generated_history(seed);
        prepare(&mut repo);
        let memo = CommitMemo::default();
        remembering(&mut repo, &memo);

        history_move(&mut repo);
        let recaptured = remembering(&mut repo, &memo);

        assert_eq!(recaptured, fresh_capture(&mut repo), "history seed {seed}");
    }
}
