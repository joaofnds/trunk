use super::{over_everything, over_the_refs};
use crate::anchor::{Anchor, FileLines, Side, Source};
use crate::delivery::Delivery;
use crate::reviewdb::ids::ThreadId;
use crate::reviewdb::minted::Provenance;
use crate::reviewdb::stale::checkout::SnapshotStanding;
use crate::reviewdb::statements::Statements;
use crate::reviewdb::{Store, open, reviews, threads};
use crate::target::{Scope, Target};
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::thread;
use tempfile::TempDir;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};

const REPO: &str = "/repo";

const OLD_SNAPSHOT: char = '1';
const NEW_SNAPSHOT: char = '2';
const SNAPSHOT: char = '3';
const SNAPSHOT_A: char = 'a';
const SNAPSHOT_B: char = 'b';
const GONE: char = '4';
const COMMIT: char = 'c';
const FIRST: char = '5';
const SECOND: char = '6';

fn store() -> (TempDir, Store) {
    let dir = TempDir::new().unwrap();
    let store = open(dir.path()).unwrap();
    (dir, store)
}

fn repo_path() -> PathBuf {
    PathBuf::from(REPO)
}

fn thread_anchored_to(store: &Store, commit: char) -> ThreadId {
    store
        .write(|tx| {
            let review_id = reviews::ensure_active(tx, &repo_path(), 0)?;
            threads::insert(
                tx,
                &review_id,
                threads::NewThread {
                    text: "comment".into(),
                    target: Target::Diff {
                        anchor: Anchor {
                            commit_oid: CommitId::repeating(commit),
                            lines: FileLines {
                                file_path: "src/main.rs".into(),
                                source: Source::Diff,
                                side: Side::New,
                                start_line: 1,
                                end_line: 2,
                            },
                        },
                        scope: Scope::Lines,
                    },
                    cached_excerpt: Some("fn main() {}".into()),
                    delivery: Delivery::Send,
                },
                0,
            )
        })
        .unwrap()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "stands in for a read that can fail"
)]
fn no_file(_: &str) -> Result<Option<String>, TrunkError> {
    Ok(None)
}

fn staleness_of(store: &Store, id: &ThreadId) -> bool {
    store
        .read(|conn| {
            conn.one("SELECT stale FROM threads WHERE id = ?1", [id], |row| {
                row.get(0)
            })
        })
        .unwrap()
}

/// The repository's verdict, as a table pairing each oid with where it stands.
/// Production works this out from the repository.
///
/// Each oid carries its own standing rather than sitting in a positional
/// list, because two adjacent lists of oids are transposable: swapping the
/// superseded and collected ones left every test here green, since both
/// standings mean stale.
fn standing_where(
    table: &[(char, SnapshotStanding)],
) -> impl Fn(CommitId, Provenance) -> Result<SnapshotStanding, TrunkError> {
    let table: HashMap<CommitId, SnapshotStanding> = table
        .iter()
        .map(|&(commit, standing)| (CommitId::repeating(commit), standing))
        .collect();

    move |oid: CommitId, _: Provenance| {
        Ok(table
            .get(&oid)
            .copied()
            .unwrap_or(SnapshotStanding::NotASnapshot))
    }
}

#[test]
fn a_superseded_snapshot_thread_is_stale() {
    let (_dir, store) = store();
    let id = thread_anchored_to(&store, OLD_SNAPSHOT);

    let changed = over_everything(
        &store,
        &repo_path(),
        &standing_where(&[
            (NEW_SNAPSHOT, SnapshotStanding::Current),
            (OLD_SNAPSHOT, SnapshotStanding::Superseded),
        ]),
        &no_file,
    )
    .unwrap();

    assert_eq!(changed, 1, "the superseded thread's value must change");
    assert!(
        staleness_of(&store, &id),
        "a thread anchored to a snapshot the repo has moved past is stale",
    );
}

#[test]
fn a_current_snapshot_thread_is_not_stale() {
    let (_dir, store) = store();
    let id = thread_anchored_to(&store, NEW_SNAPSHOT);

    over_everything(
        &store,
        &repo_path(),
        &standing_where(&[(NEW_SNAPSHOT, SnapshotStanding::Current)]),
        &no_file,
    )
    .unwrap();

    assert!(
        !staleness_of(&store, &id),
        "a thread anchored to what the repo would capture now is not stale",
    );
}

#[test]
fn a_refs_projection_updates_staleness_without_triggering_a_full_poll_refresh() {
    let (dir, store) = store();
    let id = thread_anchored_to(&store, GONE);
    let (ticker, driver) = crate::reviewdb::poll::ManualTicker::new();
    let poll_events = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let notified = std::sync::Arc::clone(&poll_events);
    let poll = crate::reviewdb::poll::spawn_ticked(dir.path(), ticker, move || {
        notified.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });

    let changed = over_the_refs(&store, &repo_path(), &|_, _| {
        Ok(Some(SnapshotStanding::Collected))
    })
    .unwrap();
    assert!(driver.run_cycle());

    assert_eq!(changed, 1);
    assert!(staleness_of(&store, &id));
    assert_eq!(poll_events.load(std::sync::atomic::Ordering::SeqCst), 0);
    store.write(|_| Ok(())).unwrap();
    assert!(driver.run_cycle());
    assert_eq!(poll_events.load(std::sync::atomic::Ordering::SeqCst), 1);
    drop(driver);
    assert!(poll.ran_and_stopped());
}

#[test]
fn a_snapshot_is_compared_once_for_all_the_threads_on_it() {
    let (_dir, store) = store();
    let first = thread_anchored_to(&store, OLD_SNAPSHOT);
    let second = thread_anchored_to(&store, OLD_SNAPSHOT);
    let compared = Cell::new(0);

    let changed = over_everything(
        &store,
        &repo_path(),
        &|_, _| {
            compared.set(compared.get() + 1);
            Ok(SnapshotStanding::Superseded)
        },
        &no_file,
    )
    .unwrap();

    assert_eq!((changed, compared.get()), (2, 1));
    assert!(staleness_of(&store, &first) && staleness_of(&store, &second));
}

#[test]
fn a_standing_error_aborts_recomputation() {
    let (_dir, store) = store();
    let first = thread_anchored_to(&store, FIRST);
    let second = thread_anchored_to(&store, SECOND);
    let calls = Cell::new(0);
    let failing_standing = |_: CommitId, _: Provenance| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            Ok(SnapshotStanding::Superseded)
        } else {
            Err(TrunkError::new(Code::GitError, "cannot compare"))
        }
    };
    let revision_before = store
        .read(crate::reviewdb::revision)
        .expect("revision before recomputation");

    let error = over_everything(&store, &repo_path(), &failing_standing, &no_file).unwrap_err();

    assert_eq!(error.code, Code::GitError);
    assert!(!staleness_of(&store, &first));
    assert!(!staleness_of(&store, &second));
    assert_eq!(
        store.read(crate::reviewdb::revision).unwrap(),
        revision_before
    );
}

#[test]
fn repository_observation_does_not_block_an_unrelated_store_write() {
    let dir = TempDir::new().unwrap();
    let store = open(dir.path()).unwrap();
    let id = thread_anchored_to(&store, SNAPSHOT);

    let changed = over_everything(
        &store,
        &repo_path(),
        &|_, _| {
            let connection = store.conn.try_lock().map_err(|_| {
                TrunkError::new(
                    Code::StoreLocked,
                    "repository observation held the store mutex",
                )
            })?;
            drop(connection);
            store.write(|tx| {
                reviews::ensure_active(tx, &PathBuf::from("/other-repo"), 1).map(|_| ())
            })?;

            Ok(SnapshotStanding::Superseded)
        },
        &no_file,
    )
    .unwrap();

    assert_eq!(changed, 1);
    assert!(staleness_of(&store, &id));
}

#[test]
fn a_newer_recomputation_wins_when_repository_state_changes_during_an_older_pass() {
    let dir = TempDir::new().unwrap();
    let store = Arc::new(open(dir.path()).unwrap());
    let id = thread_anchored_to(&store, SNAPSHOT);
    over_everything(
        &store,
        &repo_path(),
        &standing_where(&[(SNAPSHOT, SnapshotStanding::Superseded)]),
        &no_file,
    )
    .unwrap();
    assert!(staleness_of(&store, &id));

    let (older_observed, wait_for_older) = mpsc::sync_channel(0);
    let (release_older, older_released) = mpsc::sync_channel(0);
    let older_store = Arc::clone(&store);
    let older = thread::spawn(move || {
        over_everything(
            &older_store,
            &repo_path(),
            &|_, _| {
                older_observed.send(()).unwrap();
                older_released.recv().unwrap();
                Ok(SnapshotStanding::Current)
            },
            &no_file,
        )
    });
    wait_for_older.recv().unwrap();

    let (newer_observed, wait_for_newer) = mpsc::sync_channel(0);
    let newer_store = Arc::clone(&store);
    let newer = thread::spawn(move || {
        over_everything(
            &newer_store,
            &repo_path(),
            &|_, _| {
                newer_observed.send(()).unwrap();
                Ok(SnapshotStanding::Superseded)
            },
            &no_file,
        )
    });
    wait_for_newer.recv().unwrap();
    assert_eq!(newer.join().unwrap().unwrap(), 0);

    release_older.send(()).unwrap();
    assert_eq!(older.join().unwrap().unwrap(), 0);
    assert!(staleness_of(&store, &id));
}

#[test]
fn a_refs_refresh_does_not_cancel_a_pending_local_observation() {
    let (_dir, store) = store();
    let store = Arc::new(store);
    let id = thread_anchored_to(&store, SNAPSHOT);
    let (observed, wait_for_observation) = mpsc::sync_channel(0);
    let (release, released) = mpsc::sync_channel(0);
    let local_store = Arc::clone(&store);
    let local = thread::spawn(move || {
        over_everything(
            &local_store,
            &repo_path(),
            &|_, _| {
                observed.send(()).unwrap();
                released.recv().unwrap();
                Ok(SnapshotStanding::Superseded)
            },
            &no_file,
        )
    });
    wait_for_observation.recv().unwrap();
    assert_eq!(
        over_the_refs(&store, &repo_path(), &|_, _| Ok(None)).unwrap(),
        0
    );
    release.send(()).unwrap();

    assert_eq!(local.join().unwrap().unwrap(), 1);
    assert!(staleness_of(&store, &id));
}

#[test]
fn a_newer_refs_observation_fences_an_older_full_anchor_read() {
    let (_dir, store) = store();
    let store = Arc::new(store);
    let id = thread_anchored_to(&store, COMMIT);
    let (observed, wait_for_observation) = mpsc::sync_channel(0);
    let (release, released) = mpsc::sync_channel(0);
    let old_store = Arc::clone(&store);
    let old = thread::spawn(move || {
        over_everything(
            &old_store,
            &repo_path(),
            &|_, _| {
                observed.send(()).unwrap();
                released.recv().unwrap();
                Ok(SnapshotStanding::Collected)
            },
            &no_file,
        )
    });
    wait_for_observation.recv().unwrap();
    assert_eq!(
        over_the_refs(&store, &repo_path(), &|_, _| Ok(Some(
            SnapshotStanding::NotASnapshot
        )))
        .unwrap(),
        0
    );
    release.send(()).unwrap();

    assert_eq!(old.join().unwrap().unwrap(), 0);
    assert!(!staleness_of(&store, &id));
}

#[test]
fn a_collected_anchor_thread_is_stale() {
    let (_dir, store) = store();
    let id = thread_anchored_to(&store, GONE);

    let changed = over_everything(
        &store,
        &repo_path(),
        &standing_where(&[
            (NEW_SNAPSHOT, SnapshotStanding::Current),
            (GONE, SnapshotStanding::Collected),
        ]),
        &no_file,
    )
    .unwrap();

    assert_eq!(changed, 1, "the collected thread's value must change");
    assert!(
        staleness_of(&store, &id),
        "a thread whose anchor the repo no longer holds describes unrecoverable code, \
             which is the most stale a thread can be",
    );
}

#[test]
fn a_commit_diff_thread_is_never_stale() {
    let (_dir, store) = store();
    let id = thread_anchored_to(&store, COMMIT);

    over_everything(
        &store,
        &repo_path(),
        &standing_where(&[
            (NEW_SNAPSHOT, SnapshotStanding::Current),
            (OLD_SNAPSHOT, SnapshotStanding::Superseded),
        ]),
        &no_file,
    )
    .unwrap();

    assert!(
        !staleness_of(&store, &id),
        "an oid that is no snapshot of this repo is a real commit, and a commit-diff \
             thread never goes stale",
    );
}

#[test]
fn a_pass_that_changes_nothing_reports_zero() {
    let (_dir, store) = store();
    thread_anchored_to(&store, OLD_SNAPSHOT);
    let standing = standing_where(&[
        (NEW_SNAPSHOT, SnapshotStanding::Current),
        (OLD_SNAPSHOT, SnapshotStanding::Superseded),
    ]);
    over_everything(&store, &repo_path(), &standing, &no_file).unwrap();

    let changed = over_everything(&store, &repo_path(), &standing, &no_file).unwrap();

    assert_eq!(
        changed, 0,
        "a second pass over unchanged state must report no work, so the caller can stay quiet",
    );
}

#[test]
fn another_repos_threads_are_left_alone() {
    let (_dir, store) = store();
    let id = thread_anchored_to(&store, OLD_SNAPSHOT);
    let other = PathBuf::from("/other-repo");

    let changed = over_everything(
        &store,
        &other,
        &standing_where(&[
            (NEW_SNAPSHOT, SnapshotStanding::Current),
            (OLD_SNAPSHOT, SnapshotStanding::Superseded),
        ]),
        &no_file,
    )
    .unwrap();

    assert_eq!(changed, 0, "one database holds every repo");
    assert!(
        !staleness_of(&store, &id),
        "another repo's pass must not touch this repo's threads",
    );
}

#[test]
fn a_stale_thread_clears_when_its_snapshot_is_current_again() {
    let (_dir, store) = store();
    let id = thread_anchored_to(&store, SNAPSHOT_A);
    over_everything(
        &store,
        &repo_path(),
        &standing_where(&[
            (SNAPSHOT_B, SnapshotStanding::Current),
            (SNAPSHOT_A, SnapshotStanding::Superseded),
        ]),
        &no_file,
    )
    .unwrap();

    let changed = over_everything(
        &store,
        &repo_path(),
        &standing_where(&[
            (SNAPSHOT_A, SnapshotStanding::Current),
            (SNAPSHOT_B, SnapshotStanding::Superseded),
        ]),
        &no_file,
    )
    .unwrap();

    assert_eq!(changed, 1);
    assert!(
        !staleness_of(&store, &id),
        "reverting the working tree captures the same tree again, and the marker clears",
    );
}
