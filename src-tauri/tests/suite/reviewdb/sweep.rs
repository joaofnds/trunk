use std::path::PathBuf;

use trunk_git::commit_id::CommitId;
use trunk_lib::commands::review::sweep_once;
use trunk_lib::state::SweptRepos;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::{self, Store, reviews, threads};
use trunk_review::snapshot::SnapshotKind;
use trunk_review::snapshot_pins;
use trunk_review::submission::submit;

use crate::common::context::TestContext;
use crate::common::review_comments::comment_on;

struct Fixture {
    ctx: TestContext,
    store: Store,
    canonical: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let ctx = TestContext::builder()
            .with_file("a.txt", "one")
            .with_commit("c1")
            .build();
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let canonical = ctx.repo_path().canonicalize().unwrap();

        Self {
            ctx,
            store,
            canonical,
        }
    }

    fn snapshot(&self, content: &str) -> CommitId {
        std::fs::write(self.ctx.repo_path().join("a.txt"), content).unwrap();

        snapshot_pins::ensure(&self.store, &self.canonical, SnapshotKind::Workdir, 1_000).unwrap()
    }

    fn comment(&self, snapshot: CommitId) -> ThreadId {
        submit(&self.store, &self.canonical, comment_on(snapshot), 1_000).unwrap()
    }

    fn snapshot_no_thread_is_left_on(&self) -> CommitId {
        let stranded = self.snapshot("edit 1");
        let thread = self.comment(stranded);
        self.store
            .write(|tx| threads::delete(tx, &self.canonical, &thread))
            .unwrap();
        self.snapshot("edit 2");

        stranded
    }

    fn is_pinned(&self, snapshot: CommitId) -> bool {
        self.ctx
            .repo()
            .find_reference(&format!("refs/trunk/review-snapshots/{snapshot}"))
            .is_ok()
    }
}

#[test]
fn opening_the_panel_reclaims_a_pin_whose_thread_is_gone() {
    let repo = Fixture::new();
    let stranded = repo.snapshot_no_thread_is_left_on();
    let pinned_before = repo.is_pinned(stranded);

    sweep_once(&repo.store, &repo.canonical, &SweptRepos::default());

    assert!(pinned_before);
    assert!(!repo.is_pinned(stranded));
}

#[test]
fn the_sweep_runs_once_per_process_per_repo() {
    let repo = Fixture::new();
    let swept = SweptRepos::default();
    sweep_once(&repo.store, &repo.canonical, &swept);
    let garbage = repo.snapshot_no_thread_is_left_on();

    sweep_once(&repo.store, &repo.canonical, &swept);

    assert!(repo.is_pinned(garbage));
}

#[test]
fn a_review_is_deleted_where_the_sweep_after_it_fails() {
    let repo = Fixture::new();
    repo.comment(repo.snapshot("edited"));
    let list = || {
        repo.store
            .read(|conn| reviews::list(conn, &repo.canonical))
            .unwrap()
    };
    let review_id = list().remove(0).id;
    let driver = repo.ctx.review();
    std::fs::remove_dir_all(repo.ctx.repo_path().join(".git")).unwrap();

    driver.delete_review(&review_id).unwrap();

    assert!(list().is_empty());
}
