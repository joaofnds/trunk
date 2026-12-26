mod reports;

use trunk_watch::batch::Batch;
use trunk_watch::git_dirs::PathKind;

use super::Report;
use reports::report_of;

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
    use git2::Repository;
    use tempfile::TempDir;
    use trunk_git::test_repo::ignoring_target;
    use trunk_watch::error::WatchError;

    use super::super::Report;
    use super::reports::reports_from;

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
