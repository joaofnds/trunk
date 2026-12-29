use rusqlite::Connection;

use crate::reviewdb;
use crate::test_context::TestContext;

pub(crate) fn upgrade_past_this_release(context: &TestContext) {
    Connection::open(context.data_dir().join(reviewdb::DB_FILE))
        .unwrap()
        .pragma_update(None, "user_version", reviewdb::schema::CURRENT_VERSION + 1)
        .unwrap();
}
