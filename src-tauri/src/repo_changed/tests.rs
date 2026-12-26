use std::sync::mpsc::{self, Receiver};

use tauri::Listener;
use tauri::test::{MockRuntime, mock_app};

use super::*;
use crate::repo_path::fixture::REPO;

fn repository() -> WatchedRepository {
    WatchedRepository {
        repo: REPO.clone(),
        root_forms: vec![PathBuf::from("/repo")],
    }
}

#[test]
fn an_unscoped_change_names_no_path() {
    let payload = RepoChanged::whole_repo(REPO.clone());

    assert_eq!(payload.repo, *REPO);
    assert_eq!(payload.paths, [] as [String; 0]);
}

#[test]
fn a_scoped_change_names_each_path_relative_to_the_repository() {
    let payload = RepoChanged::scoped_to(
        &repository(),
        &[
            PathBuf::from("/repo/src/main.rs"),
            PathBuf::from("/repo/README.md"),
        ],
    );

    assert_eq!(payload.paths, vec!["README.md", "src/main.rs"]);
}

#[cfg(unix)]
#[test]
fn a_backslash_in_a_file_name_is_part_of_the_name() {
    let payload =
        RepoChanged::scoped_to(&repository(), &[PathBuf::from("/repo/units/a\\b.service")]);

    assert_eq!(payload.paths, vec!["units/a\\b.service"]);
}

/// The window tells such a file from others by its bytes, which this text cannot carry.
#[cfg(unix)]
#[test]
fn a_file_name_that_is_not_text_leaves_the_change_unscoped() {
    use std::os::unix::ffi::OsStrExt as _;

    let file = std::ffi::OsStr::from_bytes(b"/repo/caf\xe9.txt");

    let payload = RepoChanged::scoped_to(&repository(), &[PathBuf::from(file)]);

    assert_eq!(payload, RepoChanged::whole_repo(REPO.clone()));
}

#[test]
fn a_path_repeated_in_one_batch_is_named_once() {
    let payload = RepoChanged::scoped_to(
        &repository(),
        &[PathBuf::from("/repo/a.txt"), PathBuf::from("/repo/a.txt")],
    );

    assert_eq!(payload.paths, vec!["a.txt"]);
}

#[test]
fn a_path_outside_the_repository_leaves_the_change_unscoped() {
    let payload = RepoChanged::scoped_to(
        &repository(),
        &[
            PathBuf::from("/repo/a.txt"),
            PathBuf::from("/elsewhere/b.txt"),
        ],
    );

    assert_eq!(payload, RepoChanged::whole_repo(REPO.clone()));
}

// `notify` reports through resolved symlinks, so a repository opened under
// a symlinked path sees every event arrive under the resolved one.
#[test]
fn a_path_reported_under_the_resolved_root_is_still_named() {
    let payload = RepoChanged::scoped_to(
        &WatchedRepository {
            repo: "/var/repo".into(),
            root_forms: vec![
                PathBuf::from("/var/repo"),
                PathBuf::from("/private/var/repo"),
            ],
        },
        &[PathBuf::from("/private/var/repo/a.txt")],
    );

    assert_eq!(payload.repo, "/var/repo".into());
    assert_eq!(payload.paths, vec!["a.txt"]);
}

#[test]
fn the_repository_root_itself_leaves_the_change_unscoped() {
    let payload = RepoChanged::scoped_to(&repository(), &[PathBuf::from("/repo")]);

    assert_eq!(payload, RepoChanged::whole_repo(REPO.clone()));
}

#[test]
fn an_empty_batch_leaves_the_change_unscoped() {
    let payload = RepoChanged::scoped_to(&repository(), &[]);

    assert_eq!(payload, RepoChanged::whole_repo(REPO.clone()));
}

mod when_the_refs_were_read_again {
    use super::*;

    #[test]
    fn a_new_graph_is_announced_under_its_revision() {
        let (app, session) = with_an_open_repository();
        let changes = changes(&app);

        announce_reconciled(
            app.handle(),
            &REPO,
            session,
            &Ok(Some(ReconciledGraph {
                revision: 7,
                worktree_context_changed: false,
            })),
        );

        assert_eq!(
            changes.try_iter().collect::<Vec<_>>(),
            [RepoChanged {
                graph_revision: Some(7),
                refs_only: true,
                ..RepoChanged::whole_repo(REPO.clone())
            }]
        );
    }

    #[test]
    fn a_graph_that_stayed_the_same_is_not_announced() {
        let (app, session) = with_an_open_repository();
        let changes = changes(&app);

        announce_reconciled(app.handle(), &REPO, session, &Ok(None));

        assert_eq!(changes.try_iter().count(), 0);
    }

    #[test]
    fn a_graph_that_would_not_read_leaves_the_reading_to_the_window() {
        let (app, session) = with_an_open_repository();
        let changes = changes(&app);

        announce_reconciled(app.handle(), &REPO, session, &unreadable());

        assert_eq!(
            changes.try_iter().collect::<Vec<_>>(),
            [RepoChanged::whole_repo(REPO.clone())]
        );
    }

    #[test]
    fn a_failure_from_an_earlier_opening_is_not_announced() {
        let (app, earlier) = with_an_open_repository();
        app.state::<PublishedGraphs>().forget(&REPO);
        app.state::<PublishedGraphs>().open_session(&REPO);
        let changes = changes(&app);

        announce_reconciled(app.handle(), &REPO, earlier, &unreadable());

        assert_eq!(changes.try_iter().count(), 0);
    }

    #[test]
    fn a_repository_closed_meanwhile_is_not_announced() {
        let (app, session) = with_an_open_repository();
        let changes = changes(&app);

        announce_reconciled(
            app.handle(),
            &REPO,
            session,
            &Err(TrunkError::new(Code::NotOpen, "closed")),
        );

        assert_eq!(changes.try_iter().count(), 0);
    }

    fn with_an_open_repository() -> (tauri::App<MockRuntime>, u64) {
        let app = mock_app();
        let cache = PublishedGraphs::new(crate::state::GraphCache::default());
        cache.open_session(&REPO);
        let session = cache.session_id(&REPO).unwrap();
        app.manage(cache);

        (app, session)
    }

    fn changes(app: &tauri::App<MockRuntime>) -> Receiver<RepoChanged> {
        let (heard, changes) = mpsc::channel();
        app.listen(REPO_CHANGED.name, move |event| {
            heard
                .send(serde_json::from_str(event.payload()).unwrap())
                .unwrap();
        });

        changes
    }

    fn unreadable() -> Result<Option<ReconciledGraph>, TrunkError> {
        Err(TrunkError::new(Code::GitError, "the refs would not read"))
    }
}
