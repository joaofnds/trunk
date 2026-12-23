-- An unreleased build stamped 5 on a store that holds `unanchored_pins` and no
-- `snapshot_pins`, and such a store skips v5. Both shapes meet here.

CREATE TABLE IF NOT EXISTS snapshot_pins (
    repo_path TEXT    NOT NULL,
    oid       TEXT    NOT NULL,
    anchored  INTEGER NOT NULL DEFAULT 0,
    minted_at INTEGER NOT NULL,
    PRIMARY KEY (repo_path, oid)
);

DROP TABLE IF EXISTS unanchored_pins;
