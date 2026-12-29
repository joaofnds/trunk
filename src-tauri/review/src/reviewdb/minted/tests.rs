mod mints;

use std::path::Path;

use tempfile::TempDir;

use super::{Provenance, Snapshots, record};
use crate::reviewdb::statements::Statements;
use crate::reviewdb::{open, repo_key};
use mints::{oid, provenance};

#[test]
fn names_a_minted_oid_minted() {
    let found = provenance(|transaction| record(transaction, Path::new("/repo"), oid()).unwrap());

    assert_eq!(found, Provenance::Minted);
}

#[test]
fn names_an_oid_a_thread_named_before_mint_records_legacy() {
    let found = provenance(|transaction| {
        transaction
            .execute(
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
    let found = provenance(|transaction| record(transaction, Path::new("/other"), oid()).unwrap());

    assert_eq!(found, Provenance::Unrecorded);
}

#[test]
fn an_older_draft_that_named_no_commit_does_not_stop_the_records_from_reading() {
    let dir = TempDir::new().unwrap();
    let store = open(dir.path()).unwrap();
    store
        .write(|transaction| {
            transaction.run(
                "INSERT INTO legacy_snapshot_candidates (repo_path, oid) VALUES (?1, '')",
                [repo_key(Path::new("/repo"))],
            )
        })
        .unwrap();

    let snapshots = store
        .read(|connection| Snapshots::read(connection, Path::new("/repo")))
        .unwrap();

    assert_eq!(snapshots.provenance(oid()), Provenance::Unrecorded);
}
