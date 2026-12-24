use std::path::PathBuf;

use git2::{BranchType, Oid, Repository};
use tempfile::TempDir;

use super::{commit_file, fixture};
use crate::refs::{AheadBehindMemo, list};
use crate::test_repo::delete_loose_object;

/// `main`, tracking `origin/main` from the first of its three commits.
struct Tracking {
    dir: TempDir,
    middle: Oid,
    tip: Oid,
}

impl Tracking {
    fn new() -> Self {
        let (dir, repo) = fixture();
        let published = commit_file(&repo, "a", "1");
        repo.remote("origin", "https://example.invalid/repo.git")
            .unwrap();
        repo.reference("refs/remotes/origin/main", published, false, "fixture")
            .unwrap();
        repo.find_branch("main", BranchType::Local)
            .unwrap()
            .set_upstream(Some("origin/main"))
            .unwrap();
        let middle = commit_file(&repo, "b", "2");
        let tip = commit_file(&repo, "c", "3");

        Self { dir, middle, tip }
    }

    fn open(&self) -> Repository {
        Repository::open(self.dir.path()).unwrap()
    }

    fn shallow_file(&self) -> PathBuf {
        self.dir.path().join(".git/shallow")
    }

    /// Cuts the history off below `boundary`, as a shallow clone does.
    fn make_shallow_at(&self, boundary: Oid) {
        std::fs::write(self.shallow_file(), format!("{boundary}\n")).unwrap();
    }

    fn make_whole(&self) {
        std::fs::remove_file(self.shallow_file()).unwrap();
    }
}

/// How far `main` is ahead of its upstream and behind it, through a handle opened now.
fn counts(tracking: &Tracking, memo: &AheadBehindMemo) -> (usize, usize) {
    counts_through(&mut tracking.open(), memo)
}

fn counts_through(repo: &mut Repository, memo: &AheadBehindMemo) -> (usize, usize) {
    let main = list(repo, memo).unwrap().local.remove(0);

    (main.ahead, main.behind)
}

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
        delete_loose_object(tracking.dir.path(), tracking.middle);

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
