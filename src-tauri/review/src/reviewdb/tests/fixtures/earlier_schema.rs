use crate::reviewdb;

use crate::reviewdb::tests::fixtures::review_schema;
use crate::test_context::TestContext;

pub(crate) fn wind_back_to_v8(ctx: &TestContext) {
    let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    review_schema::undo_steps_after(&conn, 10);
    conn.execute_batch(
        "DROP TABLE thread_history;
         DROP TABLE minted_snapshots;
         DROP TABLE legacy_snapshot_candidates;
         PRAGMA user_version = 8;",
    )
    .unwrap();
}

pub(crate) fn upgraded_from_v8(ctx: &TestContext, store: reviewdb::Store) -> reviewdb::Store {
    drop(store);
    wind_back_to_v8(ctx);
    reviewdb::open(ctx.data_dir()).unwrap()
}
