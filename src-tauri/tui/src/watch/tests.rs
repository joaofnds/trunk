use std::path::PathBuf;

use git2::Repository;
use tempfile::TempDir;
use trunk_git::test_repo::fixture;
use trunk_watch::changes::{Changes, Paths};
use trunk_watch::git_dirs::GitDirs;
use trunk_watch::ignores::Ignores;
use trunk_watch::pacer::{GATHER_WINDOW, PACING_INTERVAL};
use trunk_watch::writers::Writers;

use super::{Follower, Reach, reach};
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

/// How far a batch of `relative` paths, under the repository's canonical root,
/// reaches into what the app shows.
fn reach_of_batch(relative: &[&str]) -> Reach {
    let (_dir, repo, root) = ignoring_target();
    let paths = Paths::of(relative.iter().map(|path| root.join(path))).unwrap();

    reach(
        &GitDirs::of(&repo).unwrap(),
        &mut Ignores::of(&root),
        Changes::Paths(paths),
    )
}

macro_rules! reach_cases {
        ($($name:ident: $relative:expr => $reach:ident,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(reach_of_batch(&$relative), Reach::$reach);
            }
        )*};
    }

reach_cases! {
    an_edited_tracked_file_reaches_the_repository: ["src.rs"] => Repository,
    a_moved_branch_reaches_the_repository: [".git/refs/heads/main"] => Repository,
    one_path_reaching_the_repository_makes_the_batch_reach_it: ["target/app", "src.rs"] => Repository,
    the_index_alone_reaches_the_index: [".git/index"] => Index,
    the_index_with_an_edited_file_reaches_the_repository: [".git/index", "src.rs"] => Repository,
    the_index_with_ignored_output_reaches_the_index: [".git/index", "target/app"] => Index,
    gits_bookkeeping_alone_reaches_nothing: [".git/index.lock", ".git/objects/ab/cdef"] => Nothing,
    build_output_git_ignores_reaches_nothing: ["target/debug/app"] => Nothing,
}

#[test]
fn a_moved_head_reaches_the_repository_where_the_worktree_ignores_its_git_directory() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = Repository::init_opts(
        root.join("meta"),
        git2::RepositoryInitOptions::new()
            .no_dotgit_dir(true)
            .workdir_path(&root),
    )
    .unwrap();
    commit_files(&repo, &[(".gitignore", Some("meta/\n"))], "first");
    let head = Paths::of([root.join("meta/HEAD")]).unwrap();

    let reached = reach(
        &GitDirs::of(&repo).unwrap(),
        &mut Ignores::of(&root),
        Changes::Paths(head),
    );

    assert_eq!(reached, Reach::Repository);
}

#[test]
fn ignored_output_reaches_the_repository_while_the_configuration_will_not_parse() {
    let (_dir, repo, root) = ignoring_target();
    let git = GitDirs::of(&repo).unwrap();
    std::fs::write(root.join(".git/config"), "[core\n").unwrap();
    let output = Paths::of([root.join("target/app")]).unwrap();

    let reached = reach(&git, &mut Ignores::of(&root), Changes::Paths(output));

    assert_eq!(reached, Reach::Repository);
}

#[test]
fn a_batch_lost_track_of_reaches_the_repository() {
    let (_dir, repo, root) = ignoring_target();

    let reached = reach(
        &GitDirs::of(&repo).unwrap(),
        &mut Ignores::of(&root),
        Changes::Unscoped,
    );

    assert_eq!(reached, Reach::Repository);
}

mod start {
    use std::ops::ControlFlow;
    use std::sync::mpsc;

    use git2::Repository;
    use tempfile::TempDir;

    use super::super::{Report, WatchError, start};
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

mod follower {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use notify::event::{DataChange, ModifyKind};
    use notify::{Event, EventKind};
    use tempfile::TempDir;

    use super::{
        Follower, GATHER_WINDOW, GitDirs, PACING_INTERVAL, Reach, Writers, ignoring_target,
    };

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// A follower of the repository `ignoring_target` makes, and its canonical root.
    fn follower() -> (TempDir, Follower, PathBuf) {
        let (dir, repo, root) = ignoring_target();
        let follower = Follower::new(&root, GitDirs::of(&repo).unwrap(), Writers::of(&repo));

        (dir, follower, root)
    }

    /// The file system's report that the file at `relative`, under `root`, was written.
    fn written(root: &Path, relative: &str) -> Event {
        let kind = EventKind::Modify(ModifyKind::Data(DataChange::Content));

        Event::new(kind).add_path(root.join(relative))
    }

    #[test]
    fn an_edit_is_reported_once_its_batch_is_due() {
        let (_dir, mut follower, root) = follower();

        follower.notice(ms(0), Ok(written(&root, "src.rs")));

        assert_eq!(follower.take_due(GATHER_WINDOW), Reach::Repository);
    }

    #[test]
    fn a_write_to_the_index_alone_is_reported_as_the_index() {
        let (_dir, mut follower, root) = follower();

        follower.notice(ms(0), Ok(written(&root, ".git/index")));

        assert_eq!(follower.take_due(GATHER_WINDOW), Reach::Index);
    }

    #[test]
    fn a_reported_write_to_the_index_paces_the_next_batch() {
        let (_dir, mut follower, root) = follower();
        follower.notice(ms(0), Ok(written(&root, ".git/index")));
        follower.take_due(ms(100));
        follower.notice(ms(110), Ok(written(&root, "src.rs")));

        let paced = follower.take_due(ms(110) + GATHER_WINDOW);
        let due = follower.take_due(ms(100) + PACING_INTERVAL);

        assert_eq!((paced, due), (Reach::Nothing, Reach::Repository));
    }

    #[test]
    fn gits_bookkeeping_alone_is_never_reported() {
        let (_dir, mut follower, root) = follower();

        follower.notice(ms(0), Ok(written(&root, ".git/objects/ab/cdef")));

        assert_eq!(follower.take_due(ms(5_000)), Reach::Nothing);
    }

    #[test]
    fn a_batch_that_was_not_reported_does_not_pace_the_next() {
        let (_dir, mut follower, root) = follower();
        follower.notice(ms(0), Ok(written(&root, ".git/objects/ab/cdef")));
        follower.take_due(ms(100));

        follower.notice(ms(110), Ok(written(&root, "src.rs")));

        assert_eq!(
            follower.take_due(ms(110) + GATHER_WINDOW),
            Reach::Repository
        );
    }

    #[test]
    fn a_reported_batch_paces_the_next() {
        let (_dir, mut follower, root) = follower();
        follower.notice(ms(0), Ok(written(&root, "src.rs")));
        follower.take_due(ms(100));
        follower.notice(ms(110), Ok(written(&root, "src.rs")));

        let paced = follower.take_due(ms(110) + GATHER_WINDOW);
        let due = follower.take_due(ms(100) + PACING_INTERVAL);

        assert_eq!((paced, due), (Reach::Nothing, Reach::Repository));
    }

    #[test]
    fn a_follower_holding_nothing_waits_without_a_deadline() {
        let (_dir, follower, _root) = follower();

        assert_eq!(follower.deadline(), None);
    }

    #[test]
    fn the_catch_up_after_registering_is_reported() {
        let (_dir, mut follower, _root) = follower();

        follower.catch_up(ms(0));

        assert_eq!(follower.take_due(GATHER_WINDOW), Reach::Repository);
    }

    #[test]
    fn a_due_batch_waits_for_git_to_release_the_index_lock() {
        let (_dir, mut follower, root) = follower();
        let lock = root.join(".git/index.lock");
        std::fs::write(&lock, "").unwrap();
        follower.notice(ms(0), Ok(written(&root, "src.rs")));

        let locked = follower.take_due(GATHER_WINDOW);
        std::fs::remove_file(&lock).unwrap();
        let released = follower.take_due(GATHER_WINDOW + ms(5));

        assert_eq!((locked, released), (Reach::Nothing, Reach::Repository));
    }
}
