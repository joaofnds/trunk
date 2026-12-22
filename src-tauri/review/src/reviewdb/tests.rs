use super::*;
use tempfile::TempDir;

fn count_reviews(store: &Store) -> i64 {
    store
        .read(|conn| {
            conn.query_row("SELECT COUNT(*) FROM reviews", [], |row| row.get(0))
                .map_err(sqlite_error)
        })
        .unwrap()
}

fn insert_review(store: &Store, id: &str) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO reviews (id, repo_path, title, created_at, updated_at)
                     VALUES (?1, '/repo', 'title', 0, 0)",
                [id],
            )
            .map_err(sqlite_error)?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn readiness_accepts_an_existing_empty_database_without_initializing_it() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DB_FILE);
    drop(Connection::open(&path).unwrap());
    let before = std::fs::read(&path).unwrap();

    verify_readable(dir.path()).unwrap();

    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn readiness_refuses_an_unversioned_partial_schema() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DB_FILE);
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch(
        "CREATE TABLE store_meta (revision INTEGER); INSERT INTO store_meta VALUES (0);",
    )
    .unwrap();
    drop(conn);
    let before = std::fs::read(&path).unwrap();

    let error = verify_readable(dir.path()).unwrap_err();

    assert_eq!(error.code, Code::StoreIncomplete);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn readiness_reads_a_live_store_without_changing_its_data() {
    let dir = TempDir::new().unwrap();
    let store = open(dir.path()).unwrap();
    insert_review(&store, "READINESS");
    let before = store.read(revision).unwrap();

    verify_readable(dir.path()).unwrap();

    assert_eq!(store.read(revision).unwrap(), before);
    assert_eq!(count_reviews(&store), 1);
}

#[test]
fn readiness_preserves_the_existing_database_bytes() {
    let dir = TempDir::new().unwrap();
    let store = open(dir.path()).unwrap();
    insert_review(&store, "READINESS");
    drop(store);
    let path = dir.path().join(DB_FILE);
    let before = std::fs::read(&path).unwrap();

    verify_readable(dir.path()).unwrap();

    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn readiness_refuses_corruption_without_quarantining_it() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DB_FILE);
    let bytes = b"corrupt review data";
    std::fs::write(&path, bytes).unwrap();

    let error = verify_readable(dir.path()).unwrap_err();

    assert_eq!(error.code, Code::StoreCorrupt);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn readiness_refuses_a_newer_store_without_mutating_it() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DB_FILE);
    let conn = Connection::open(&path).unwrap();
    conn.pragma_update(None, "user_version", schema::CURRENT_VERSION + 1)
        .unwrap();
    drop(conn);
    let before = std::fs::read(&path).unwrap();

    let error = verify_readable(dir.path()).unwrap_err();

    assert_eq!(error.code, Code::StoreNewer);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn readiness_does_not_create_a_missing_store_or_directory() {
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("missing");

    assert!(verify_readable(&missing).is_err());
    assert!(!missing.exists());
}

#[test]
fn readiness_does_not_migrate_an_old_store() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DB_FILE);
    let conn = Connection::open(&path).unwrap();
    conn.pragma_update(None, "user_version", 1).unwrap();
    drop(conn);
    let before = std::fs::read(&path).unwrap();

    assert!(verify_readable(dir.path()).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn opens_migrates_and_reopens() {
    let dir = TempDir::new().unwrap();

    let store = open(dir.path()).unwrap();
    insert_review(&store, "FIRSTREV");
    drop(store);

    let reopened = open(dir.path()).unwrap();

    assert_eq!(
        schema::user_version(&reopened.conn.lock().unwrap()).unwrap(),
        schema::CURRENT_VERSION,
        "an empty data dir must migrate to the current schema version",
    );
    assert_eq!(
        count_reviews(&reopened),
        1,
        "a row written through the first handle must survive reopening",
    );
}

#[test]
fn a_read_sees_one_snapshot_while_another_connection_commits() {
    let dir = TempDir::new().unwrap();
    let reader = open(dir.path()).unwrap();
    let writer = open(dir.path()).unwrap();

    let (before, after) = reader
        .read(|conn| {
            let count = || {
                conn.query_row("SELECT COUNT(*) FROM reviews", [], |row| {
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
/// handler is not consulted for — so this is what stands behind the claim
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
                    .write(|tx| {
                        let seen: i64 = tx
                            .query_row(
                                "SELECT updated_at FROM reviews WHERE id = 'COUNTER1'",
                                [],
                                |r| r.get(0),
                            )
                            .map_err(sqlite_error)?;
                        tx.execute(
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

    let a = bump(Arc::clone(&first), 50);
    let b = bump(Arc::clone(&second), 50);
    a.join().unwrap();
    b.join().unwrap();

    let total: i64 = first
        .read(|conn| {
            conn.query_row(
                "SELECT updated_at FROM reviews WHERE id = 'COUNTER1'",
                [],
                |r| r.get(0),
            )
            .map_err(sqlite_error)
        })
        .unwrap();
    assert_eq!(
        total, 100,
        "every increment must land — a lost update is the failure SQLite was chosen to avoid",
    );
}

#[test]
fn a_newer_user_version_is_refused_untouched() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DB_FILE);
    {
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", schema::CURRENT_VERSION + 1)
            .unwrap();
    }
    let before = std::fs::read(&path).unwrap();

    let err = open(dir.path()).expect_err("a newer store must be refused");

    assert_eq!(err.code, Code::StoreNewer);
    assert_eq!(
        before,
        std::fs::read(&path).unwrap(),
        "a refused store must be left byte-unchanged, never quarantined",
    );
}

#[test]
fn an_unreadable_db_is_quarantined_and_the_store_starts_empty() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DB_FILE);
    std::fs::write(&path, b"this is not a sqlite database at all").unwrap();
    std::fs::write(dir.path().join("reviews.db-wal"), b"stale wal").unwrap();
    std::fs::write(dir.path().join("reviews.db-shm"), b"stale shm").unwrap();

    let store = open(dir.path()).expect("an unreadable store must start empty, not fail");
    insert_review(&store, "AFTERQ12");

    assert_eq!(
        count_reviews(&store),
        1,
        "the fresh store starts empty and is writable",
    );
    assert!(
        dir.path().join("reviews.db.corrupt").exists(),
        "the database itself must be quarantined, never deleted",
    );
    assert_eq!(
        std::fs::read(dir.path().join("reviews.db.corrupt")).unwrap(),
        b"this is not a sqlite database at all",
        "quarantine must preserve the unreadable bytes for recovery",
    );
    assert_ne!(
        std::fs::read(dir.path().join("reviews.db-wal")).unwrap(),
        b"stale wal",
        "no stale sidecar may survive beside the fresh db — it would be a corrupt store again",
    );
}

#[test]
fn quarantine_moves_the_wal_sidecars_with_the_database() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DB_FILE);
    std::fs::write(&path, b"db").unwrap();
    std::fs::write(dir.path().join("reviews.db-wal"), b"wal").unwrap();
    std::fs::write(dir.path().join("reviews.db-shm"), b"shm").unwrap();

    quarantine_db(&path).unwrap();

    assert!(
        !path.exists()
            && !dir.path().join("reviews.db-wal").exists()
            && !dir.path().join("reviews.db-shm").exists(),
        "all three files leave together",
    );
    assert!(
        dir.path().join("reviews.db.corrupt").exists()
            && dir.path().join("reviews.db.corrupt-wal").exists()
            && dir.path().join("reviews.db.corrupt-shm").exists(),
        "all three arrive together — a sidecar left behind is the corruption again",
    );
}

#[test]
fn a_second_quarantine_preserves_the_first() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DB_FILE);

    std::fs::write(&path, b"first").unwrap();
    quarantine_db(&path).unwrap();
    std::fs::write(&path, b"second").unwrap();
    quarantine_db(&path).unwrap();

    assert_eq!(
        std::fs::read(dir.path().join("reviews.db.corrupt")).unwrap(),
        b"first",
        "an occupied sidecar name must not be overwritten",
    );
    assert_eq!(
        std::fs::read(dir.path().join("reviews.db.corrupt-2")).unwrap(),
        b"second",
    );
}
