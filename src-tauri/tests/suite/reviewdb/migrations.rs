use crate::common::rendered_threads::rendered_threads;
use trunk_git::commit_id::CommitId;
use trunk_git::error::Code;
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::drafts::{self, Draft};
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::stale;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::target::Scope;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::common::review_schema;
use crate::reviewdb::fixtures::anchored_threads::a_diff_thread_on;
use crate::reviewdb::fixtures::comments::{
    draft, full_file_submission, member, reply_from, submission,
};
use crate::reviewdb::fixtures::earlier_schema::upgraded_from_v8;
use crate::reviewdb::fixtures::stored::seen;

/// A frozen snapshot of the v1 DDL that later rungs read, written directly so
/// this test proves the migration is additive against a REAL v1 store rather
/// than one this build already upgraded on the way in.
const V1_SNAPSHOT: &str = r"
CREATE TABLE reviews (
    id         TEXT PRIMARY KEY,
    repo_path  TEXT    NOT NULL,
    title      TEXT    NOT NULL,
    published  INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE threads (
    id          TEXT PRIMARY KEY,
    review_id   TEXT    NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    body        TEXT    NOT NULL,
    channel     TEXT    NOT NULL CHECK (channel IN ('human', 'agent')),
    state       TEXT    NOT NULL DEFAULT 'open'
                CHECK (state IN ('open', 'addressed', 'done', 'dismissed')),
    stale       INTEGER NOT NULL DEFAULT 0,
    anchor_kind TEXT    NOT NULL CHECK (anchor_kind IN ('diff', 'commit', 'none')),
    commit_oid  TEXT,
    file_path   TEXT,
    source      TEXT CHECK (source IS NULL OR source IN ('Diff', 'FullFile')),
    side        TEXT CHECK (side IS NULL OR side IN ('Old', 'New')),
    start_line  INTEGER,
    end_line    INTEGER,
    excerpt     TEXT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE review_commits (
    review_id TEXT    NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    oid       TEXT    NOT NULL,
    position  INTEGER NOT NULL,
    PRIMARY KEY (review_id, oid)
);

CREATE TABLE drafts (
    repo_path   TEXT PRIMARY KEY,
    body        TEXT    NOT NULL,
    anchor_kind TEXT    NOT NULL CHECK (anchor_kind IN ('diff', 'commit', 'none')),
    commit_oid  TEXT,
    file_path   TEXT,
    source      TEXT CHECK (source IS NULL OR source IN ('Diff', 'FullFile')),
    side        TEXT CHECK (side IS NULL OR side IN ('Old', 'New')),
    start_line  INTEGER,
    end_line    INTEGER,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE repo_snapshots (
    repo_path            TEXT PRIMARY KEY,
    working_tree_snapshot TEXT,
    index_snapshot        TEXT,
    updated_at            INTEGER NOT NULL
);

PRAGMA user_version = 1;
";

/// The v1 `threads` CHECK lists the anchor kinds v1 knew, and a migrated store
/// still carries that constraint, so widening it needs the table rebuilt.
#[test]
fn a_migrated_store_accepts_the_current_file_anchor_kind() {
    let ctx = TestContext::new_empty();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let kinds: String = store
        .read(|conn| {
            conn.query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'threads'",
                [],
                |row| row.get(0),
            )
            .map_err(|e| trunk_git::error::TrunkError::new(Code::Store, e.to_string()))
        })
        .unwrap();

    assert!(
        kinds.contains("current_file"),
        "the anchor_kind CHECK must admit a current-file thread, or every insert is refused",
    );
}

/// Rebuilding `threads` means dropping it, and `replies` cascades from it. With
/// foreign keys left on for the rebuild every reply in the store is deleted on
/// the way to a schema change that was supposed to add columns.
#[test]
fn the_v8_rebuild_keeps_the_replies_hanging_off_a_thread() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();

    let thread_id = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let id = submit(&store, &canonical, submission("root"), 1_000).unwrap();
        store
            .write(|tx| {
                reviewdb::replies::add(
                    tx,
                    &canonical,
                    &id,
                    "a reply",
                    Channel::Human,
                    Delivery::Send,
                    1_001,
                )
            })
            .unwrap();
        id
    };

    // Wind the store back to v7's shape and let the ladder run v8 over real data.
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        review_schema::undo_steps_after(&conn, 10);
        conn.execute_batch(
            "ALTER TABLE threads DROP COLUMN pin_block;
             ALTER TABLE threads DROP COLUMN pin_ordinal;
             ALTER TABLE threads DROP COLUMN resolved_start_line;
             DROP TABLE thread_history;
             DROP TABLE minted_snapshots;
             DROP TABLE legacy_snapshot_candidates;
             PRAGMA user_version = 7;",
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();
    let thread = threads
        .iter()
        .find(|t| t.id == thread_id)
        .expect("the thread");
    assert_eq!(
        thread.replies.len(),
        1,
        "a schema rebuild must not cascade every reply out of the store",
    );
}

#[test]
fn a_thread_saved_before_whole_file_comments_reads_back_as_about_its_lines() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &store,
        &canonical,
        full_file_submission("a\nb\nc", 1, 3, Scope::Lines),
        1_000,
    )
    .unwrap();
    drop(store);
    let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    review_schema::undo_steps_after(&conn, 12);
    conn.execute_batch("PRAGMA user_version = 12;").unwrap();
    drop(conn);

    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert!(!threads[0].whole_file);
}

mod from_v1 {
    use std::path::Path;

    use super::*;
    use crate::reviewdb::fixtures::comments::human_reply;

    const REPO: &str = "/repo";

    /// A v1 store holding a review of one thread and one commit, opened by this build.
    fn migrated() -> (tempfile::TempDir, reviewdb::Store) {
        let dir = tempfile::tempdir().unwrap();
        let v1 = rusqlite::Connection::open(dir.path().join(reviewdb::DB_FILE)).unwrap();
        v1.execute_batch(V1_SNAPSHOT).unwrap();
        v1.execute_batch(
            "INSERT INTO reviews (id, repo_path, title, published, created_at, updated_at)
             VALUES ('REVIEW01', '/repo', 'title', 0, 1000, 1000);
             INSERT INTO threads (id, review_id, body, channel, anchor_kind, created_at, updated_at)
             VALUES ('THREAD01', 'REVIEW01', 'pre-existing', 'human', 'none', 1000, 1000);
             INSERT INTO review_commits (review_id, oid, position)
             VALUES ('REVIEW01', 'dddddddddddddddddddddddddddddddddddddddd', 0);",
        )
        .unwrap();
        drop(v1);

        let store = reviewdb::open(dir.path()).unwrap();
        (dir, store)
    }

    #[test]
    fn the_store_reaches_the_current_version() {
        let (_dir, store) = migrated();

        let version = store.read(reviewdb::schema::user_version).unwrap();

        assert_eq!(version, reviewdb::schema::CURRENT_VERSION);
    }

    #[test]
    fn a_review_survives() {
        let (_dir, store) = migrated();

        let reviews = store
            .read(|c| reviewdb::reviews::list(c, Path::new(REPO)))
            .unwrap();

        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[0].id, ReviewId::from("REVIEW01"));
    }

    #[test]
    fn a_commit_survives_without_a_subject() {
        let (_dir, store) = migrated();

        let commits = store
            .read(|c| reviewdb::commits::list(c, &ReviewId::from("REVIEW01")))
            .unwrap();

        assert_eq!(commits, [member(CommitId::repeating('d'), "")]);
    }

    #[test]
    fn a_thread_takes_replies() {
        let (_dir, store) = migrated();

        let thread = ThreadId::from("THREAD01");
        let reply = human_reply(&store, Path::new(REPO), &thread, "a v2 reply");

        let replies = store
            .read(|c| {
                reviewdb::replies::list_for_threads(
                    c,
                    std::slice::from_ref(&thread),
                    Channel::Human,
                )
            })
            .unwrap();
        assert_eq!(replies[&thread].len(), 1);
        assert_eq!(replies[&thread][0].id, reply);
    }
}

#[test]
fn an_agent_reply_saved_before_unread_signalling_reads_seen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("root"), 1_000).unwrap();
    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Agent);
    drop(store);
    let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    review_schema::undo_steps_after(&conn, 14);
    conn.execute_batch("PRAGMA user_version = 14;").unwrap();
    drop(conn);

    let store = reviewdb::open(ctx.data_dir()).unwrap();

    assert!(seen(&store, &thread_id, &reply_id));
}

/// An earlier, unreleased build stamped `user_version = 5` for a different
/// table. A store it migrated must still work: without a reconciling step the
/// ladder skips v5 and every snapshot write fails on a missing table.
#[test]
fn a_store_from_the_earlier_v5_is_reconciled() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();

    // Reproduce that store: a current one, wound back to exactly what the
    // earlier v5 produced — its table gone, the dead one present, no column a
    // later rung adds, stamped 5.
    reviewdb::open(ctx.data_dir()).unwrap();
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        review_schema::undo_steps_after(&conn, 10);
        conn.execute_batch(
            "DROP TABLE snapshot_pins;
             CREATE TABLE unanchored_pins (
                 repo_path TEXT NOT NULL, oid TEXT NOT NULL, seen_at INTEGER NOT NULL,
                 PRIMARY KEY (repo_path, oid));
             ALTER TABLE threads DROP COLUMN pin_block;
             ALTER TABLE threads DROP COLUMN pin_ordinal;
             ALTER TABLE threads DROP COLUMN resolved_start_line;
             DROP TABLE thread_history;
             DROP TABLE minted_snapshots;
             DROP TABLE legacy_snapshot_candidates;
             PRAGMA user_version = 5;",
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000)
        .expect("a store from the earlier v5 must still take a comment");
}

/// An unreleased commit numbered this same cleanup 8. A dev store that ran it
/// has exactly the schema v7 produces, so the version is the only thing wrong.
/// Refusing it would tell the user to restart, which never helps.
#[test]
fn a_store_from_the_unreleased_v8_is_accepted() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();

    reviewdb::open(ctx.data_dir()).unwrap();
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        review_schema::undo_steps_after(&conn, 10);
        conn.execute_batch(
            "CREATE TABLE pin_seq (repo_path TEXT PRIMARY KEY, next INTEGER NOT NULL);
             DROP TABLE thread_history;
             DROP TABLE minted_snapshots;
             DROP TABLE legacy_snapshot_candidates;
             PRAGMA user_version = 8;",
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("still works"), 1_000).unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();
    assert_eq!(threads.len(), 1, "a v8 dev store must still take a comment");
}

/// The renumber is for that one known shape only. A store stamped 8 by anything
/// else — a future build — is still refused, untouched.
#[test]
fn a_store_newer_than_the_current_version_is_still_refused() {
    let ctx = TestContext::new_empty();

    reviewdb::open(ctx.data_dir()).unwrap();
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        conn.execute_batch(&format!(
            "PRAGMA user_version = {};",
            reviewdb::schema::CURRENT_VERSION + 1
        ))
        .unwrap();
    }

    let err = reviewdb::open(ctx.data_dir()).unwrap_err();
    assert_eq!(
        err.code,
        Code::StoreNewer,
        "a truly newer store must be refused"
    );

    let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(
        version,
        reviewdb::schema::CURRENT_VERSION + 1,
        "a refused store must be left untouched"
    );
}

/// A store the unreleased build stamped 8 carries v7's schema, not v8's. Once
/// this build's own v8 exists, the version alone can no longer tell the two
/// apart, so the ladder asks the schema instead: a store stamped 8 with none of
/// v8's columns is demoted to 7 and migrated properly.
///
/// Without this the store is read as fully migrated and every current-file
/// write fails against a column that is not there.
#[test]
fn a_store_stamped_eight_without_the_pin_columns_is_migrated() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();

    reviewdb::open(ctx.data_dir()).unwrap();
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        review_schema::undo_steps_after(&conn, 10);
        conn.execute_batch(
            "ALTER TABLE threads DROP COLUMN pin_block;
             ALTER TABLE threads DROP COLUMN pin_ordinal;
             ALTER TABLE threads DROP COLUMN resolved_start_line;
             DROP TABLE thread_history;
             DROP TABLE minted_snapshots;
             DROP TABLE legacy_snapshot_candidates;
             PRAGMA user_version = 8;",
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("still works"), 1_000).unwrap();

    let has_pin_block: bool = store
        .read(|conn| {
            conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('threads')
                 WHERE name = 'pin_block')",
                [],
                |row| row.get(0),
            )
            .map_err(|e| trunk_git::error::TrunkError::new(Code::Store, e.to_string()))
        })
        .unwrap();
    assert!(
        has_pin_block,
        "a store stamped 8 by the unreleased build must be brought up to a real v8, \
         or every current-file write fails against a column that is not there",
    );
}

/// The ordinary v8 store: several comments on one unchanged tree share a
/// snapshot, a draft names it too, and another repo's draft names nothing.
/// The upgrade must take all of it, or the store refuses to open.
#[test]
fn a_store_with_many_anchors_on_one_snapshot_upgrades() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let shared = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    submit(&store, &canonical, a_diff_thread_on(shared), 1_001).unwrap();
    submit(&store, &canonical, a_diff_thread_on(shared), 1_002).unwrap();
    let drafted = Draft {
        commit_oid: Some(shared),
        ..draft("half typed")
    };
    drafts::autosave(&store, &canonical, &drafted, 1_003).unwrap();
    let elsewhere = canonical.join("elsewhere");
    drafts::autosave(&store, &elsewhere, &draft("on no commit"), 1_004).unwrap();

    let store = upgraded_from_v8(&ctx, store);

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    stale::recompute(&store, &canonical).unwrap();
    let threads = store
        .read(|conn| {
            let review_id = reviewdb::reviews::active(conn, &canonical)?.unwrap();
            reviewdb::threads::list_for_review(conn, &review_id, Channel::Human)
        })
        .unwrap();
    assert_eq!(threads.len(), 2);
    assert!(
        threads.iter().all(|t| t.stale),
        "both threads on the shared snapshot describe superseded code",
    );
}
