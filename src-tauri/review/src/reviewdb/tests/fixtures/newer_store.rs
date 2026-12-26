use rusqlite::Connection;

use crate::reviewdb;
use crate::test_context::TestContext;

/// As a newer Trunk does, whether this one is running or not.
pub(crate) fn upgrade_past_this_release(ctx: &TestContext) {
    Connection::open(ctx.data_dir().join(reviewdb::DB_FILE))
        .unwrap()
        .pragma_update(None, "user_version", reviewdb::schema::CURRENT_VERSION + 1)
        .unwrap();
}
