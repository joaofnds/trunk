mod tracking;

use super::commits::commit_file;
use crate::refs::{AheadBehindMemo, list};
use crate::test_repo::delete_loose_object;
use tracking::{Tracking, counts, counts_through};

#[test]
fn a_branch_names_its_upstream() {
    let tracking = Tracking::new();

    let refs = list(&mut tracking.open(), &AheadBehindMemo::default()).unwrap();

    assert_eq!(refs.local[0].upstream.as_deref(), Some("origin/main"));
}

#[test]
fn a_branch_counts_the_commits_it_is_ahead() {
    let tracking = Tracking::new();

    assert_eq!(counts(&tracking, &AheadBehindMemo::default()), (2, 0));
}

mod with_the_counts_of_the_listing_before {
    use super::*;

    #[test]
    fn walks_no_commit_between_tips_that_have_not_moved() {
        let tracking = Tracking::new();
        let memo = AheadBehindMemo::default();
        counts(&tracking, &memo);
        delete_loose_object(&tracking.open(), tracking.middle);

        assert_eq!(counts(&tracking, &memo), (2, 0));
    }

    #[test]
    fn counts_afresh_once_the_upstream_moves() {
        let tracking = Tracking::new();
        let memo = AheadBehindMemo::default();
        counts(&tracking, &memo);
        tracking
            .open()
            .reference("refs/remotes/origin/main", tracking.middle, true, "push")
            .unwrap();

        assert_eq!(counts(&tracking, &memo), (1, 0));
    }

    #[test]
    fn counts_afresh_once_the_branch_moves() {
        let tracking = Tracking::new();
        let memo = AheadBehindMemo::default();
        counts(&tracking, &memo);
        commit_file(&tracking.open(), "d", "4");

        assert_eq!(counts(&tracking, &memo), (3, 0));
    }

    #[test]
    fn counts_afresh_once_the_shallow_boundary_moves() {
        let tracking = Tracking::new();
        let memo = AheadBehindMemo::default();
        counts(&tracking, &memo);
        tracking.make_shallow_at(tracking.tip);

        assert_eq!(counts(&tracking, &memo), (1, 1));
    }

    #[test]
    fn keeps_nothing_a_handle_read_under_an_older_boundary() {
        let tracking = Tracking::new();
        let memo = AheadBehindMemo::default();
        tracking.make_shallow_at(tracking.tip);
        let mut opened_shallow = tracking.open();
        tracking.make_whole();
        counts_through(&mut opened_shallow, &memo);

        assert_eq!(counts(&tracking, &memo), (2, 0));
    }
}
