mod access;
mod another_repository;
mod archive;
mod batch;
mod commits;
mod current_file;
mod deleting;
mod derived_state;
mod document;
mod drafts;
mod editing;
mod events;
mod excerpts;
mod fixtures;
mod history;
mod last_action;
mod lines_that_are_no_run;
mod migrations;
mod pins;
mod replies;
mod reviews;
mod revision;
mod snapshots;
mod staleness;
mod superseded_snapshots;
mod threads;
mod transitions;

use tempfile::TempDir;

use super::test_store::{count_reviews, insert_review};
use super::*;

#[test]
fn a_read_sees_one_snapshot_while_another_connection_commits() {
    let dir = TempDir::new().unwrap();
    let reader = open(dir.path()).unwrap();
    let writer = open(dir.path()).unwrap();

    let (before, after) = reader
        .read(|connection| {
            let count = || {
                connection
                    .query_row("SELECT COUNT(*) FROM reviews", [], |row| {
                        row.get::<_, i64>(0)
                    })
                    .map_err(sqlite_error)
            };
            let before = count()?;
            insert_review(&writer, "MIDREAD1");

            Ok((before, count()?))
        })
        .unwrap();

    assert_eq!(
        before, after,
        "a commit landing between two queries of one read must not reach the second",
    );
    assert_eq!(count_reviews(&reader), 1, "the next read sees the commit");
}

/// Two `Store`s over one file, each running the read-then-write shape every
/// transaction in this design has. Under the default `Deferred` behavior the
/// second writer's upgrade fails with `SQLITE_BUSY_SNAPSHOT`, which the busy
/// handler is not consulted for, so this is what stands behind the claim
/// that `busy_timeout` covers contention.
#[test]
fn two_connections_serialize_read_then_write() {
    use std::sync::Arc;
    use std::thread;

    let dir = TempDir::new().unwrap();
    let first = Arc::new(open(dir.path()).unwrap());
    let second = Arc::new(open(dir.path()).unwrap());
    insert_review(&first, "COUNTER1");

    let bump = |store: Arc<Store>, times: usize| {
        thread::spawn(move || {
            for _ in 0..times {
                store
                    .write(|transaction| {
                        let seen: i64 = transaction
                            .query_row(
                                "SELECT updated_at FROM reviews WHERE id = 'COUNTER1'",
                                [],
                                |r| r.get(0),
                            )
                            .map_err(sqlite_error)?;
                        transaction
                            .execute(
                                "UPDATE reviews SET updated_at = ?1 WHERE id = 'COUNTER1'",
                                [seen + 1],
                            )
                            .map_err(sqlite_error)?;

                        Ok(())
                    })
                    .expect("a contended read-then-write must wait, not fail");
            }
        })
    };

    let first_bumps = bump(Arc::clone(&first), 50);
    let second_bumps = bump(Arc::clone(&second), 50);
    first_bumps.join().unwrap();
    second_bumps.join().unwrap();

    let total: i64 = first
        .read(|connection| {
            connection
                .query_row(
                    "SELECT updated_at FROM reviews WHERE id = 'COUNTER1'",
                    [],
                    |r| r.get(0),
                )
                .map_err(sqlite_error)
        })
        .unwrap();
    assert_eq!(
        total, 100,
        "every increment must land, since a lost update is the failure SQLite was chosen to avoid",
    );
}
