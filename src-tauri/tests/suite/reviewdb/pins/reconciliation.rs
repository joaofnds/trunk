use trunk_review::reviewdb::{pins, stale};

use crate::common::context::TestContext;
use crate::common::repository_manifest::repository_manifest;
use crate::reviewdb::fixtures::anchored_threads::SWEEP_NOW;
use crate::reviewdb::fixtures::review_repo::ReviewRepo;

/// A pin made by a build older than the record has a ref and no row.
mod when_a_pin_has_no_record {
    use super::*;

    /// A real clock, since at `1_000` the grace window reaches back past zero and any mint
    /// time counts as recent.
    const NOW: i64 = 1_756_000_000;

    /// An unknown ref proves nothing about whether a comment still needs it.
    #[test]
    fn the_first_sweep_keeps_it() {
        let repo = ReviewRepo::new();
        let legacy = repo.snapshot("legacy", NOW);
        repo.snapshot("current", NOW + 1);
        repo.forget(&legacy);

        repo.sweep(NOW + 2);

        assert!(repo.is_pinned(&legacy));
    }

    #[test]
    fn a_sweep_past_the_grace_window_reclaims_it() {
        let repo = ReviewRepo::new();
        let legacy = repo.snapshot("legacy", 1_000);
        repo.snapshot("current", 1_001);
        repo.forget(&legacy);
        repo.sweep(1_002);

        repo.sweep(SWEEP_NOW);

        assert!(!repo.is_pinned(&legacy));
    }

    #[test]
    fn a_sweep_keeps_it_while_a_thread_anchors_to_it() {
        let repo = ReviewRepo::new();
        let anchored = repo.snapshot("commented", 1_000);
        repo.comment_on(&anchored, 1_000);
        repo.snapshot("moved on", 1_001);
        repo.forget(&anchored);
        repo.sweep(1_002);

        repo.sweep(SWEEP_NOW);

        assert!(repo.is_pinned(&anchored));
    }

    #[test]
    fn a_sweep_keeps_it_while_it_is_current() {
        let repo = ReviewRepo::new();
        let current = repo.snapshot("edited", 1_000);
        repo.forget(&current);
        repo.sweep(1_002);

        repo.sweep(SWEEP_NOW);

        assert!(repo.is_pinned(&current));
    }
}

/// A manual gc or another tool can delete the ref and leave its row, which nothing else
/// would ever remove.
mod when_a_record_has_no_ref {
    use super::*;

    #[test]
    fn a_sweep_drops_it() {
        let repo = ReviewRepo::new();
        let vanished = repo.snapshot("edited", 1_000);
        repo.delete_ref(&vanished);

        repo.sweep(1_001);

        assert!(!repo.is_recorded(&vanished));
    }

    #[test]
    fn a_sweep_does_not_count_it_as_reclaimed() {
        let repo = ReviewRepo::new();
        let vanished = repo.snapshot("gone", 1_000);
        repo.snapshot("current", 1_001);
        repo.delete_ref(&vanished);

        let reclaimed = repo.sweep(SWEEP_NOW);

        assert_eq!(reclaimed, 0);
    }

    /// The refs are walked first, so a snapshot minted since has a ref the walk never saw.
    #[test]
    fn reconciling_keeps_one_minted_after_the_refs_were_walked() {
        let repo = ReviewRepo::new();
        let unseen = "3333333333333333333333333333333333333333";
        let walked: [String; 0] = [];

        repo.store
            .write(|tx| {
                pins::mark_minted(tx, &repo.canonical, unseen, 5_000)?;
                pins::reconcile(tx, &repo.canonical, &walked, 5_000)
            })
            .unwrap();

        assert!(repo.is_recorded(unseen));
    }
}

/// A concurrent gc can lock a ref, or a permission refuse its deletion. The rest of the
/// batch must not be stranded with it.
#[cfg(unix)]
mod when_no_ref_can_be_deleted {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    use trunk_git::error::TrunkError;

    use super::*;

    fn repo_with_three_unused_pins() -> (ReviewRepo, [String; 3]) {
        let repo = ReviewRepo::new();
        let unused = [
            repo.snapshot("edit 1", 1_000),
            repo.snapshot("edit 2", 1_001),
            repo.snapshot("edit 3", 1_002),
        ];
        repo.snapshot("current", 1_003);

        (repo, unused)
    }

    /// Sweep while git's folder is read-only. Deleting a packed ref rewrites
    /// packed-refs and needs a lock file in that folder, so every deletion fails.
    fn sweep_while_locked(repo: &ReviewRepo) -> Result<usize, TrunkError> {
        let packed = std::process::Command::new("git")
            .args(["pack-refs", "--all"])
            .current_dir(repo.ctx.repo_path())
            .status()
            .unwrap();
        assert!(packed.success());
        let git_dir = repo.ctx.repo_path().join(".git");
        let writable = std::fs::metadata(&git_dir).unwrap().permissions();
        std::fs::set_permissions(&git_dir, Permissions::from_mode(0o500)).unwrap();

        let swept = repo.try_sweep(SWEEP_NOW);

        std::fs::set_permissions(&git_dir, writable).unwrap();
        swept
    }

    #[test]
    fn the_sweep_succeeds_and_leaves_every_ref() {
        let (repo, unused) = repo_with_three_unused_pins();

        let swept = sweep_while_locked(&repo);

        assert!(swept.is_ok(), "{swept:?}");
        assert!(unused.iter().all(|oid| repo.is_pinned(oid)));
    }

    #[test]
    fn a_later_sweep_deletes_them_all() {
        let (repo, unused) = repo_with_three_unused_pins();
        sweep_while_locked(&repo).unwrap();

        repo.sweep(SWEEP_NOW);

        assert!(!unused.iter().any(|oid| repo.is_pinned(oid)));
    }
}

#[test]
fn empty_review_recomputation_leaves_the_repository_untouched() {
    let ctx = TestContext::builder()
        .with_file("tracked.txt", "tracked")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("untracked.txt"), "untracked").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = trunk_review::reviewdb::open(ctx.data_dir()).unwrap();
    let before = repository_manifest(ctx.repo_path());

    let first = stale::recompute(&store, &canonical).unwrap();
    let second = stale::recompute(&store, &canonical).unwrap();

    assert_eq!((first, second), (0, 0));
    assert_eq!(repository_manifest(ctx.repo_path()), before);
}
