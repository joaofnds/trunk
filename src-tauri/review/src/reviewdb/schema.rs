//! Schema DDL and the `user_version` migration ladder.
//!
//! The version guard runs on every store access path — open, read and write —
//! never open-time only: a still-running old process whose poll fires after a
//! newer build migrated the store must refuse that operation too (D4).

use super::sqlite_error;
use rusqlite::Connection;
use trunk_git::error::{Code, TrunkError};

pub const CURRENT_VERSION: i64 = 16;

const V1: &str = r"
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

CREATE TABLE active_review (
    repo_path TEXT PRIMARY KEY,
    review_id TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE
);

CREATE TABLE repo_snapshots (
    repo_path            TEXT PRIMARY KEY,
    working_tree_snapshot TEXT,
    index_snapshot        TEXT,
    updated_at            INTEGER NOT NULL
);

CREATE INDEX reviews_by_repo   ON reviews(repo_path);
CREATE INDEX threads_by_review ON threads(review_id);
CREATE INDEX threads_by_anchor ON threads(commit_oid, file_path);
";

const V2: &str = r"
CREATE TABLE replies (
    id         TEXT PRIMARY KEY,
    thread_id  TEXT    NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    body       TEXT    NOT NULL,
    channel    TEXT    NOT NULL CHECK (channel IN ('human', 'agent')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX replies_by_thread ON replies(thread_id, created_at);
";

/// The commit's subject line, stored at add time so the doc renders with no
/// repository open and a gc'd snapshot commit keeps its label. Rows
/// from before v3 carry '' and render as "(no subject)".
const V3: &str = r"
ALTER TABLE review_commits ADD COLUMN subject TEXT NOT NULL DEFAULT '';
";

/// One-row mutation counter (plan §5.3): `data_version` tells the poll that
/// SOME connection committed; `revision` is what makes the emit meaningful,
/// because the draft autosave commits without bumping it.
const V4: &str = r"
CREATE TABLE store_meta (revision INTEGER NOT NULL);
INSERT INTO store_meta (revision) VALUES (0);
";

/// Every snapshot this repo has handed to a caller, and whether a thread ever
/// anchored to it (D8, TRUNK-61).
///
/// `ensure_review_snapshot` records the snapshot here in the same breath as it
/// pins it, before any caller can act on the oid. A comment is submitted as two
/// separate calls, so between them the snapshot has no thread; this row is what
/// says the snapshot was handed out and may still be in use. `anchored` flips
/// the first time a thread names the oid, and only an anchored snapshot can
/// ever become garbage — once its threads are gone, nothing will name it again,
/// because a fresh comment gets a fresh snapshot.
const V5: &str = r"
CREATE TABLE snapshot_pins (
    repo_path TEXT    NOT NULL,
    oid       TEXT    NOT NULL,
    anchored  INTEGER NOT NULL DEFAULT 0,
    minted_at INTEGER NOT NULL,
    PRIMARY KEY (repo_path, oid)
);
";

/// Reconcile the two shapes `user_version = 5` ever meant.
///
/// An earlier, unreleased build stamped 5 for a different table
/// (`unanchored_pins`, a two-pass sweep record that no longer exists). A store
/// migrated by it would otherwise skip the V5 above and reach this build with
/// no `snapshot_pins` at all, which fails every snapshot write. Both shapes
/// converge here: create the table if it is missing, drop the dead one if it is
/// present. Losing the old table costs nothing — its rows recorded sweep
/// observations, which the current design does not use.
const V6: &str = r"
CREATE TABLE IF NOT EXISTS snapshot_pins (
    repo_path TEXT    NOT NULL,
    oid       TEXT    NOT NULL,
    anchored  INTEGER NOT NULL DEFAULT 0,
    minted_at INTEGER NOT NULL,
    PRIMARY KEY (repo_path, oid)
);

DROP TABLE IF EXISTS unanchored_pins;
";

/// Retire the guard machinery an earlier, unreleased shape of this feature
/// needed, and accept a store that already ran it.
///
/// The sweep used to decide a pin was garbage and delete its ref afterwards,
/// outside the transaction. Four successive guards tried to make that window
/// safe and each was defeated; the sweep now does both in one transaction, so
/// nothing needs guarding. `grants`, `grant_id` and `pin_seq` were those
/// guards' bookkeeping. `pin_seq` is dropped here; the two dead columns on
/// `snapshot_pins` are left in place, because SQLite would need a table rebuild
/// to remove them and they cost a byte each. None of it shipped, so no store in
/// the wild carries data worth keeping.
const V7: &str = r"
DROP TABLE IF EXISTS pin_seq;
";

/// The content pin a current-file thread anchors by, and the anchor kind that
/// names it.
///
/// `pin_block` is the selected lines verbatim, newline-joined and line-ending
/// normalised; `pin_ordinal` is which occurrence of that block the user picked,
/// 0-based, and is a display hint only — staleness is block presence alone, so
/// keying it on the ordinal would mark a thread stale when an EARLIER twin is
/// deleted. `resolved_start_line` is where the block sits now, written at insert
/// from the range the user selected and rewritten by every stale pass, read by
/// the frontend so the occurrence search happens once and in Rust.
///
/// The pinned file and its range at pin time reuse `file_path`, `start_line`
/// and `end_line`, the columns every other anchor kind already fills, so the
/// doc renderer and the CLI reach a current-file thread's location through the
/// path they already have.
///
/// The table is rebuilt rather than extended by `ALTER TABLE`, because
/// `anchor_kind`'s CHECK is baked into the v1 DDL and `SQLite` has no way to
/// widen a constraint in place. The twelve-step rebuild is its documented
/// route, and the indexes go back on afterwards because dropping the table
/// takes them with it.
const V8: &str = r"
CREATE TABLE threads_v8 (
    id          TEXT PRIMARY KEY,
    review_id   TEXT    NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    body        TEXT    NOT NULL,
    channel     TEXT    NOT NULL CHECK (channel IN ('human', 'agent')),
    state       TEXT    NOT NULL DEFAULT 'open'
                CHECK (state IN ('open', 'addressed', 'done', 'dismissed')),
    stale       INTEGER NOT NULL DEFAULT 0,
    anchor_kind TEXT    NOT NULL
                CHECK (anchor_kind IN ('diff', 'commit', 'none', 'current_file')),
    commit_oid  TEXT,
    file_path   TEXT,
    source      TEXT CHECK (source IS NULL OR source IN ('Diff', 'FullFile')),
    side        TEXT CHECK (side IS NULL OR side IN ('Old', 'New')),
    start_line  INTEGER,
    end_line    INTEGER,
    excerpt     TEXT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    pin_block           TEXT,
    pin_ordinal         INTEGER,
    resolved_start_line INTEGER
);

INSERT INTO threads_v8 (id, review_id, body, channel, state, stale, anchor_kind,
                        commit_oid, file_path, source, side, start_line, end_line,
                        excerpt, created_at, updated_at)
SELECT id, review_id, body, channel, state, stale, anchor_kind,
       commit_oid, file_path, source, side, start_line, end_line,
       excerpt, created_at, updated_at
FROM threads;

DROP TABLE threads;
ALTER TABLE threads_v8 RENAME TO threads;

CREATE INDEX threads_by_review ON threads(review_id);
CREATE INDEX threads_by_anchor ON threads(commit_oid, file_path);
";

/// Trunk's own record of the snapshots it minted, which is what makes an oid a
/// snapshot (TRUNK-193).
///
/// A commit's author cannot answer that: git lets any commit claim the author a
/// snapshot carries. `snapshot_pins` cannot either, since a thread on any commit
/// writes a row there and the sweep deletes rows the pin repair still needs.
/// `minted_snapshots` is never deleted, and nothing writes it but the mint path
/// and this migration. The migration copies in the pointers in
/// `repo_snapshots`, which only the mint path ever wrote, so they are the mint
/// record a v8 build kept.
///
/// Stores from before this version minted snapshots with no record of them.
/// `legacy_snapshot_candidates` freezes, once, every oid a thread or draft named
/// when the store migrated, and nothing writes it again. Only an oid in it is
/// still judged by the snapshot author, so a commit fetched after the upgrade
/// can never be taken for a snapshot, while a thread on an old snapshot keeps
/// its stale marker.
const V9: &str = r"
CREATE TABLE minted_snapshots (
    repo_path TEXT NOT NULL,
    oid       TEXT NOT NULL,
    PRIMARY KEY (repo_path, oid)
);

CREATE TABLE legacy_snapshot_candidates (
    repo_path TEXT NOT NULL,
    oid       TEXT NOT NULL,
    PRIMARY KEY (repo_path, oid)
);

INSERT INTO legacy_snapshot_candidates (repo_path, oid)
SELECT r.repo_path, t.commit_oid
FROM threads t JOIN reviews r ON r.id = t.review_id
WHERE t.commit_oid IS NOT NULL
UNION
SELECT repo_path, commit_oid FROM drafts WHERE commit_oid IS NOT NULL;

INSERT INTO minted_snapshots (repo_path, oid)
SELECT repo_path, working_tree_snapshot FROM repo_snapshots
WHERE working_tree_snapshot IS NOT NULL
UNION
SELECT repo_path, index_snapshot FROM repo_snapshots WHERE index_snapshot IS NOT NULL;
";

/// A thread's history, one row per state change (`reviewdb::history`). Rows
/// order by their write time, which the app and the CLI read off this one
/// host's clock; the order only decides where the card draws a change among
/// the replies, so a clock step back can misplace a row and nothing else.
const V10: &str = r"
CREATE TABLE thread_history (
    thread_id  TEXT    NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    state      TEXT    NOT NULL,
    channel    TEXT    NOT NULL CHECK (channel IN ('human', 'agent')),
    commit_oid TEXT,
    created_at INTEGER NOT NULL
);

CREATE INDEX thread_history_by_thread ON thread_history(thread_id, created_at);
";

/// A review the user put away. The agent reads only reviews that are not
/// archived, and the app lists them apart.
const V11: &str = r"
ALTER TABLE reviews ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
";

/// A comment the user holds back from the agent until they send the batch. It
/// replaces the review-wide `published` latch, so a review is published once
/// any of its threads is sent. Everything in a review that was not yet
/// published becomes held, so nothing the user never sent reaches the agent.
const V12: &str = r"
ALTER TABLE threads ADD COLUMN pending INTEGER NOT NULL DEFAULT 0;
ALTER TABLE replies ADD COLUMN pending INTEGER NOT NULL DEFAULT 0;

UPDATE threads SET pending = 1
WHERE review_id IN (SELECT id FROM reviews WHERE published = 0);

UPDATE replies SET pending = 1
WHERE thread_id IN (SELECT id FROM threads WHERE pending = 1);

ALTER TABLE reviews DROP COLUMN published;
";

/// A thread about a whole file rather than a range of its lines. Its line
/// columns still span the file, which is what the content pin of a current-file
/// thread needs to go stale on any edit.
const V13: &str = r"
ALTER TABLE threads ADD COLUMN whole_file INTEGER NOT NULL DEFAULT 0;
";

/// A draft written for a whole-file comment. Its anchor is the same as a
/// selection of every line, so only this tells the two drafts apart.
const V14: &str = r"
ALTER TABLE drafts ADD COLUMN whole_file INTEGER NOT NULL DEFAULT 0;
";

/// Whether the app has shown the user a reply, which is what makes its thread
/// unread. Nothing records which earlier replies the user read, so every reply
/// already stored counts as seen rather than flagging every past answer at once.
/// The default stays 0 so an insert that forgets the column raises the signal
/// instead of hiding it.
const V15: &str = r"
ALTER TABLE replies ADD COLUMN seen INTEGER NOT NULL DEFAULT 0;

UPDATE replies SET seen = 1;
";

/// A thread following its commit through a rewrite (TRUNK-430). Each follow is a
/// row naming the commit and lines it left and the ones it reached. The first
/// row's `from` side is the commit the thread was written on, which every later
/// follow compares against, so following back onto it clears `code_changed`.
const V16: &str = r"
CREATE TABLE thread_follows (
    thread_id    TEXT    NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    from_oid     TEXT    NOT NULL,
    to_oid       TEXT    NOT NULL,
    from_start   INTEGER,
    from_end     INTEGER,
    to_start     INTEGER,
    to_end       INTEGER,
    code_changed INTEGER NOT NULL,
    created_at   INTEGER NOT NULL
);

CREATE INDEX thread_follows_by_thread ON thread_follows(thread_id, created_at);

ALTER TABLE threads ADD COLUMN code_changed INTEGER NOT NULL DEFAULT 0;
";

/// A dev store may carry `user_version = 8` from an unreleased commit that numbered
/// an earlier cleanup 8, before this build's own v8 existed.
///
/// Its schema is what v7 produces, so the version is the only thing wrong: renumber it
/// to 7 so the ladder brings it up to a real 8. Refusing it would tell the user to
/// restart, which never helps, and leave the app unusable against that store forever.
///
/// The version is no longer enough to tell that store from a properly migrated
/// one, so this asks the schema: a store stamped 8 that lacks v8's own columns
/// did not run v8, whatever stamped it. Probing `pin_seq` instead would miss the
/// store that unreleased build produced and then dropped its own `pin_seq` from,
/// and would accept a stamped-8 store carrying neither.
///
/// # Errors
///
/// Returns the `SQLite` error when reading the version, probing for the
/// column, or restamping the version fails.
pub fn accept_unreleased_v8(conn: &Connection) -> Result<(), TrunkError> {
    if user_version(conn)? != 8 {
        return Ok(());
    }

    if has_column(conn, "threads", "pin_block")? {
        return Ok(());
    }

    conn.execute_batch("PRAGMA user_version = 7;")
        .map_err(sqlite_error)?;

    Ok(())
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, TrunkError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2)",
        rusqlite::params![table, column],
        |row| row.get(0),
    )
    .map_err(sqlite_error)
}

/// The schema version stamped on the store.
///
/// # Errors
///
/// Returns the `SQLite` error when the pragma will not read.
pub fn user_version(conn: &Connection) -> Result<i64, TrunkError> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(sqlite_error)
}

/// Refuse a store whose schema this build does not know. Explicit, never silent,
/// never destructive — the caller surfaces a restart prompt.
///
/// # Errors
///
/// Returns `store_newer` when the store's schema is newer than this build
/// knows, and the `SQLite` error when the version will not read.
pub fn version_guard(conn: &Connection) -> Result<(), TrunkError> {
    if user_version(conn)? > CURRENT_VERSION {
        return Err(TrunkError::new(
            Code::StoreNewer,
            "This review store was written by a newer version of Trunk. Restart Trunk to pick it up",
        ));
    }

    Ok(())
}

/// Bring the store up to `CURRENT_VERSION`.
///
/// The version is re-read INSIDE the immediate transaction. Reading it outside
/// makes the ladder non-atomic: two processes opening a fresh store both see
/// version 0, the loser's `CREATE TABLE` fails "already exists", and — before
/// `sqlite_error` learned to classify corruption — that error quarantined a
/// perfectly healthy database.
///
/// # Errors
///
/// Returns `store_newer` when the store is newer than this build, and the
/// `SQLite` error when a migration step or the transaction fails.
pub fn migrate(conn: &Connection) -> Result<(), TrunkError> {
    version_guard(conn)?;

    // v8 rebuilds `threads`, and `replies` cascades from it. With foreign keys
    // left on, dropping the old table deletes every reply in the store on the
    // way to a migration that only meant to add columns. SQLite ignores this
    // pragma inside a transaction, so it goes before BEGIN and is restored
    // after COMMIT, which is the rebuild procedure SQLite documents.
    let foreign_keys: bool = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .map_err(sqlite_error)?;
    conn.pragma_update(None, "foreign_keys", "OFF")
        .map_err(sqlite_error)?;

    let result = migrate_in_transaction(conn);

    conn.pragma_update(None, "foreign_keys", foreign_keys)
        .map_err(sqlite_error)?;

    result
}

fn migrate_in_transaction(conn: &Connection) -> Result<(), TrunkError> {
    conn.execute_batch("BEGIN IMMEDIATE")
        .map_err(sqlite_error)?;

    let applied = apply_pending(conn);
    if applied.is_err() {
        let _ = conn.execute_batch("ROLLBACK");
        return applied;
    }
    conn.execute_batch("COMMIT").map_err(sqlite_error)?;

    Ok(())
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn apply_pending(conn: &Connection) -> Result<(), TrunkError> {
    version_guard(conn)?;

    if user_version(conn)? < 1 {
        conn.execute_batch(&format!("{V1} PRAGMA user_version = 1;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 2 {
        conn.execute_batch(&format!("{V2} PRAGMA user_version = 2;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 3 {
        conn.execute_batch(&format!("{V3} PRAGMA user_version = 3;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 4 {
        conn.execute_batch(&format!("{V4} PRAGMA user_version = 4;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 5 {
        conn.execute_batch(&format!("{V5} PRAGMA user_version = 5;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 6 {
        conn.execute_batch(&format!("{V6} PRAGMA user_version = 6;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 7 {
        conn.execute_batch(&format!("{V7} PRAGMA user_version = 7;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 8 {
        conn.execute_batch(&format!("{V8} PRAGMA user_version = 8;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 9 {
        conn.execute_batch(&format!("{V9} PRAGMA user_version = 9;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 10 {
        conn.execute_batch(&format!("{V10} PRAGMA user_version = 10;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 11 {
        conn.execute_batch(&format!("{V11} PRAGMA user_version = 11;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 12 {
        conn.execute_batch(&format!("{V12} PRAGMA user_version = 12;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 13 {
        conn.execute_batch(&format!("{V13} PRAGMA user_version = 13;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 14 {
        conn.execute_batch(&format!("{V14} PRAGMA user_version = 14;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 15 {
        conn.execute_batch(&format!("{V15} PRAGMA user_version = 15;"))
            .map_err(sqlite_error)?;
    }
    if user_version(conn)? < 16 {
        conn.execute_batch(&format!("{V16} PRAGMA user_version = 16;"))
            .map_err(sqlite_error)?;
    }

    Ok(())
}
