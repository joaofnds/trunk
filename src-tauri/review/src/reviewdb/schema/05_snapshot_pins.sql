-- Every snapshot this repo has handed to a caller, and whether a thread ever
-- anchored to it.
--
-- `ensure_review_snapshot` records the snapshot here in the same breath as it
-- pins it, before any caller can act on the oid. A comment is submitted as two
-- separate calls, so between them the snapshot has no thread; this row is what
-- says the snapshot was handed out and may still be in use. `anchored` flips
-- the first time a thread names the oid, and only an anchored snapshot can
-- ever become garbage: once its threads are gone, nothing will name it again,
-- because a fresh comment gets a fresh snapshot.

CREATE TABLE snapshot_pins (
    repo_path TEXT    NOT NULL,
    oid       TEXT    NOT NULL,
    anchored  INTEGER NOT NULL DEFAULT 0,
    minted_at INTEGER NOT NULL,
    PRIMARY KEY (repo_path, oid)
);
