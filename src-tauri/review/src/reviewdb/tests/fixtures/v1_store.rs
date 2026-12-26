use rusqlite::Connection;

use crate::reviewdb::{self, repo_key};
use crate::test_context::TestContext;
use crate::test_review::ReviewRepo;

/// The first schema as it shipped, so the steps after it run over a store no later build wrote.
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

/// A review with a thread and a commit in it, written at the first schema and upgraded since.
pub(crate) fn repo_upgraded_from_v1() -> ReviewRepo {
    let ctx = TestContext::new_empty();
    let repo_path = repo_key(&ctx.repo_path().canonicalize().unwrap());
    let v1 = Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    v1.execute_batch(V1_SNAPSHOT).unwrap();
    v1.execute_batch(&format!(
        "INSERT INTO reviews (id, repo_path, title, published, created_at, updated_at)
         VALUES ('REVIEW01', '{repo_path}', 'title', 0, 1000, 1000);
         INSERT INTO threads (id, review_id, body, channel, anchor_kind, created_at, updated_at)
         VALUES ('THREAD01', 'REVIEW01', 'pre-existing', 'human', 'none', 1000, 1000);
         INSERT INTO review_commits (review_id, oid, position)
         VALUES ('REVIEW01', 'dddddddddddddddddddddddddddddddddddddddd', 0);",
    ))
    .unwrap();
    drop(v1);

    ReviewRepo::over(ctx)
}
