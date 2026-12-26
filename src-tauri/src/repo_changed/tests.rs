mod changes;
pub(crate) mod reports;
mod sessions;

use super::*;
use crate::repo_path::fixture::REPO;
use changes::files;

#[test]
fn an_unscoped_change_names_no_path() {
    let payload = RepoChanged::whole_repo(REPO.clone());

    assert_eq!(
        payload,
        RepoChanged {
            repo: REPO.clone(),
            change: WhatChanged::Unscoped,
        }
    );
}

#[test]
fn a_scoped_change_names_each_path_relative_to_the_repository() {
    let payload = RepoChanged::scoped_to(
        REPO.clone(),
        &[PathBuf::from("src/main.rs"), PathBuf::from("README.md")],
    );

    assert_eq!(payload, files(["README.md", "src/main.rs"]));
}

#[cfg(unix)]
#[test]
fn a_backslash_in_a_file_name_is_part_of_the_name() {
    let payload = RepoChanged::scoped_to(REPO.clone(), &[PathBuf::from("units/a\\b.service")]);

    assert_eq!(payload, files(["units/a\\b.service"]));
}

/// The window tells such a file from others by its bytes, which this text cannot carry.
#[cfg(unix)]
#[test]
fn a_file_name_that_is_not_text_leaves_the_change_unscoped() {
    use std::os::unix::ffi::OsStrExt as _;

    let file = std::ffi::OsStr::from_bytes(b"caf\xe9.txt");

    let payload = RepoChanged::scoped_to(REPO.clone(), &[PathBuf::from(file)]);

    assert_eq!(payload, RepoChanged::whole_repo(REPO.clone()));
}

#[test]
fn a_path_repeated_in_one_batch_is_named_once() {
    let payload = RepoChanged::scoped_to(
        REPO.clone(),
        &[PathBuf::from("a.txt"), PathBuf::from("a.txt")],
    );

    assert_eq!(payload, files(["a.txt"]));
}

#[test]
fn a_path_outside_the_repository_leaves_the_change_unscoped() {
    let payload = RepoChanged::scoped_to(
        REPO.clone(),
        &[PathBuf::from("a.txt"), PathBuf::from("/elsewhere/b.txt")],
    );

    assert_eq!(payload, RepoChanged::whole_repo(REPO.clone()));
}

#[test]
fn the_repository_root_itself_leaves_the_change_unscoped() {
    let payload = RepoChanged::scoped_to(REPO.clone(), &[PathBuf::new()]);

    assert_eq!(payload, RepoChanged::whole_repo(REPO.clone()));
}

#[test]
fn an_empty_batch_leaves_the_change_unscoped() {
    let payload = RepoChanged::scoped_to(REPO.clone(), &[]);

    assert_eq!(payload, RepoChanged::whole_repo(REPO.clone()));
}

mod when_the_refs_were_read_again {
    use super::reports::reported_changes;
    use super::sessions::{unreadable, with_an_open_repository};
    use super::*;

    #[test]
    fn a_new_graph_is_announced_under_its_revision() {
        let (app, session) = with_an_open_repository();
        let changes = reported_changes(&app);

        announce_reconciled(
            app.handle(),
            session,
            &Ok(Some(ReconciledGraph {
                revision: GraphRevision::numbered(7),
                worktree_context_changed: false,
            })),
        );

        assert_eq!(
            changes.try_iter().collect::<Vec<_>>(),
            [RepoChanged {
                repo: REPO.clone(),
                change: WhatChanged::Refs {
                    revision: GraphRevision::numbered(7),
                    worktree_context_changed: false,
                },
            }]
        );
    }

    #[test]
    fn a_graph_that_stayed_the_same_is_not_announced() {
        let (app, session) = with_an_open_repository();
        let changes = reported_changes(&app);

        announce_reconciled(app.handle(), session, &Ok(None));

        assert_eq!(changes.try_iter().count(), 0);
    }

    #[test]
    fn a_graph_that_would_not_read_leaves_the_reading_to_the_window() {
        let (app, session) = with_an_open_repository();
        let changes = reported_changes(&app);

        announce_reconciled(app.handle(), session, &unreadable());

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
        let changes = reported_changes(&app);

        announce_reconciled(app.handle(), earlier, &unreadable());

        assert_eq!(changes.try_iter().count(), 0);
    }

    #[test]
    fn a_repository_closed_meanwhile_is_not_announced() {
        let (app, session) = with_an_open_repository();
        let changes = reported_changes(&app);

        announce_reconciled(
            app.handle(),
            session,
            &Err(TrunkError::new(Code::NotOpen, "closed")),
        );

        assert_eq!(changes.try_iter().count(), 0);
    }
}
