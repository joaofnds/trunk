use std::path::PathBuf;

use git2::Repository;
use tempfile::TempDir;
use trunk_git::test_repo::fixture;
use trunk_watch::batch::Batch;
use trunk_watch::git_dirs::PathKind;

use super::Report;
use crate::fixture::commit_files;

/// A repository ignoring `target/`, with `src.rs` committed, and its canonical path.
fn ignoring_target() -> (TempDir, Repository, PathBuf) {
    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            (".gitignore", Some("target/\n")),
            ("src.rs", Some("fn main() {}\n")),
        ],
        "first",
    );
    let root = dir.path().canonicalize().unwrap();

    (dir, repo, root)
}

fn report_of(kinds: &[PathKind]) -> Report {
    Report::of(&Batch::Paths(
        kinds.iter().map(|&kind| ("path".into(), kind)).collect(),
    ))
}

#[test]
fn a_change_to_the_index_alone_is_reported_as_the_index() {
    let report = report_of(&[PathKind::Index]);

    assert!(matches!(report, Report::IndexChanged), "{report:?}");
}

#[test]
fn a_change_to_the_index_and_a_file_is_reported_as_the_repository() {
    let report = report_of(&[PathKind::Index, PathKind::Worktree]);

    assert!(matches!(report, Report::Changed), "{report:?}");
}

#[test]
fn an_unscoped_change_is_reported_as_the_repository() {
    let report = Report::of(&Batch::Unscoped);

    assert!(matches!(report, Report::Changed), "{report:?}");
}

mod start {
    use std::ops::ControlFlow;
    use std::sync::mpsc;

    use git2::Repository;
    use tempfile::TempDir;
    use trunk_watch::error::WatchError;

    use super::super::{Report, start};
    use super::ignoring_target;

    /// The first `wanted` reports of a watch of `root`, which it is then told to stop.
    /// The watch starts past the test's setup writes, so none of them is reported as
    /// a change made after it.
    fn reports_from(root: std::path::PathBuf, wanted: usize) -> mpsc::Receiver<Report> {
        trunk_watch::settled::file_events_settled();
        let (sender, reports) = mpsc::channel();
        let mut left = wanted;
        start(root, move |report| {
            sender.send(report).unwrap();
            left -= 1;
            if left == 0 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .unwrap();

        reports
    }

    #[test]
    fn a_watch_reports_the_catch_up_and_then_an_edit() {
        let (_dir, _repo, root) = ignoring_target();
        let reports = reports_from(root.clone(), 2);

        let catch_up = reports.recv().unwrap();
        std::fs::write(root.join("src.rs"), "fn main() { edited() }\n").unwrap();
        let edit = reports.recv().unwrap();

        assert!(
            matches!((&catch_up, &edit), (Report::Changed, Report::Changed)),
            "{catch_up:?} {edit:?}"
        );
    }

    #[test]
    fn a_watch_reports_a_write_to_the_index_alone_as_the_index() {
        let (_dir, repo, root) = ignoring_target();
        let reports = reports_from(root, 2);

        let catch_up = reports.recv().unwrap();
        let mut index = repo.index().unwrap();
        index.remove_path(std::path::Path::new("src.rs")).unwrap();
        index.write().unwrap();
        let unstaged = reports.recv().unwrap();

        assert!(
            matches!(
                (&catch_up, &unstaged),
                (Report::Changed, Report::IndexChanged)
            ),
            "{catch_up:?} {unstaged:?}"
        );
    }

    #[test]
    fn a_watch_told_to_stop_ends_and_lets_its_listener_go() {
        let (_dir, _repo, root) = ignoring_target();
        let reports = reports_from(root, 1);

        let catch_up = reports.recv();
        let after = reports.recv();

        assert!(
            matches!((&catch_up, &after), (Ok(Report::Changed), Err(_))),
            "{catch_up:?} {after:?}"
        );
    }

    #[test]
    fn a_watch_of_a_path_holding_no_repository_is_unavailable_for_the_reason_git_gives() {
        let dir = TempDir::new().unwrap();
        let git_says = Repository::open(dir.path())
            .err()
            .unwrap()
            .message()
            .to_owned();

        let report = reports_from(dir.path().to_owned(), 1).recv().unwrap();

        assert!(
            matches!(
                &report,
                Report::Unavailable(error @ WatchError::Open(_)) if error.to_string() == git_says
            ),
            "{report:?}"
        );
    }
}
