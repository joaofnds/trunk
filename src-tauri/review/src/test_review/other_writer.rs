use crate::reviewdb;

use crate::test_context::TestContext;

/// `SQLite` takes no other write while this is held.
pub(crate) fn writing_elsewhere(ctx: &TestContext) -> rusqlite::Connection {
    let elsewhere = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    elsewhere.execute_batch("BEGIN IMMEDIATE").unwrap();

    elsewhere
}
