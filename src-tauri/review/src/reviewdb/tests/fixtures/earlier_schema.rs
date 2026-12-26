use rusqlite::Connection;

use crate::reviewdb;
use crate::test_review::ReviewRepo;

/// The undo of each schema step from v8 up, newest first. A step added to the ladder adds its
/// undo here.
const UNDO: &[(u32, &str)] = &[
    (
        16,
        "ALTER TABLE threads DROP COLUMN code_changed;
         DROP TABLE thread_follows;",
    ),
    (15, "ALTER TABLE replies DROP COLUMN seen;"),
    (14, "ALTER TABLE drafts DROP COLUMN whole_file;"),
    (13, "ALTER TABLE threads DROP COLUMN whole_file;"),
    (
        12,
        "ALTER TABLE threads DROP COLUMN pending;
         ALTER TABLE replies DROP COLUMN pending;
         ALTER TABLE reviews ADD COLUMN published INTEGER NOT NULL DEFAULT 1;",
    ),
    (11, "ALTER TABLE reviews DROP COLUMN archived;"),
    (10, "DROP TABLE thread_history;"),
    (
        9,
        "DROP TABLE minted_snapshots;
         DROP TABLE legacy_snapshot_candidates;",
    ),
    (
        8,
        "ALTER TABLE threads DROP COLUMN pin_block;
         ALTER TABLE threads DROP COLUMN pin_ordinal;
         ALTER TABLE threads DROP COLUMN resolved_start_line;",
    ),
];

impl ReviewRepo {
    /// The store as a release at schema `version` left it, opened by this one.
    pub(crate) fn upgraded_from(self, version: u32) -> Self {
        self.upgraded_from_rows(version, "")
    }

    /// As [`upgraded_from`](Self::upgraded_from), where `rows` writes what only that release did.
    pub(crate) fn upgraded_from_rows(self, version: u32, rows: &str) -> Self {
        let Self { ctx, store, .. } = self;
        drop(store);

        let conn = Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        for (_, undo) in UNDO.iter().filter(|(step, _)| *step > version) {
            conn.execute_batch(undo).unwrap();
        }
        conn.execute_batch(rows).unwrap();
        conn.pragma_update(None, "user_version", version).unwrap();
        drop(conn);

        Self::over(ctx)
    }
}
