use super::{Provenance, Snapshots, provenance_of, record};
use crate::reviewdb::statements::Statements;
use crate::reviewdb::{open, repo_key};
use std::path::Path;
use tempfile::TempDir;
use trunk_git::commit_id::CommitId;

fn oid() -> CommitId {
    CommitId::repeating('1')
}

fn provenance(seed: impl FnOnce(&rusqlite::Transaction<'_>)) -> Provenance {
    let dir = TempDir::new().unwrap();
    let store = open(dir.path()).unwrap();
    store
        .write(|tx| {
            seed(tx);
            Ok(())
        })
        .unwrap();
    store
        .read(|conn| provenance_of(conn, Path::new("/repo"), oid()))
        .unwrap()
}

#[test]
fn names_a_minted_oid_minted() {
    let found = provenance(|tx| record(tx, Path::new("/repo"), oid()).unwrap());

    assert_eq!(found, Provenance::Minted);
}

#[test]
fn names_an_oid_a_thread_named_before_mint_records_legacy() {
    let found = provenance(|tx| {
        tx.execute(
            "INSERT INTO legacy_snapshot_candidates (repo_path, oid) VALUES (?1, ?2)",
            rusqlite::params![repo_key(Path::new("/repo")), oid().to_string()],
        )
        .unwrap();
    });

    assert_eq!(found, Provenance::Legacy);
}

#[test]
fn names_any_other_oid_unrecorded() {
    assert_eq!(provenance(|_| {}), Provenance::Unrecorded);
}

#[test]
fn reads_only_the_records_of_its_own_repo() {
    let found = provenance(|tx| record(tx, Path::new("/other"), oid()).unwrap());

    assert_eq!(found, Provenance::Unrecorded);
}

/// Trunk once saved a comment left unsent on a commit without its commit, and the upgrade
/// that began the mint record copied the empty id in.
#[test]
fn an_older_draft_that_named_no_commit_does_not_stop_the_records_from_reading() {
    let dir = TempDir::new().unwrap();
    let store = open(dir.path()).unwrap();
    store
        .write(|tx| {
            tx.run(
                "INSERT INTO legacy_snapshot_candidates (repo_path, oid) VALUES (?1, '')",
                [repo_key(Path::new("/repo"))],
            )
        })
        .unwrap();

    let snapshots = store
        .read(|conn| Snapshots::read(conn, Path::new("/repo")))
        .unwrap();

    assert_eq!(snapshots.provenance(oid()), Provenance::Unrecorded);
}
