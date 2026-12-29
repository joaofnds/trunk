use std::path::Path;

use tempfile::TempDir;
use trunk_git::commit_id::CommitId;

use crate::reviewdb::minted::{Provenance, provenance_of};
use crate::reviewdb::open;

pub(super) fn oid() -> CommitId {
    CommitId::repeating('1')
}

pub(super) fn provenance(seed: impl FnOnce(&rusqlite::Transaction<'_>)) -> Provenance {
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
