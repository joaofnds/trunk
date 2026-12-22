use super::{Provenance, provenance_of, record};
use crate::reviewdb::{open, repo_key};
use std::path::Path;
use tempfile::TempDir;

const OID: &str = "1111111111111111111111111111111111111111";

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
        .read(|conn| provenance_of(conn, Path::new("/repo"), OID))
        .unwrap()
}

#[test]
fn names_a_minted_oid_minted() {
    let found = provenance(|tx| record(tx, Path::new("/repo"), OID).unwrap());

    assert_eq!(found, Provenance::Minted);
}

#[test]
fn names_an_oid_a_thread_named_before_mint_records_legacy() {
    let found = provenance(|tx| {
        tx.execute(
            "INSERT INTO legacy_snapshot_candidates (repo_path, oid) VALUES (?1, ?2)",
            rusqlite::params![repo_key(Path::new("/repo")), OID],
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
    let found = provenance(|tx| record(tx, Path::new("/other"), OID).unwrap());

    assert_eq!(found, Provenance::Unrecorded);
}
