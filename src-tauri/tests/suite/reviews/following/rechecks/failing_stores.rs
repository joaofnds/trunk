use trunk_review::reviewdb;

use crate::reviews::fixtures::stored::Stored;

pub(super) fn behind_the_stores_back(repo: &Stored, sql: &str) {
    rusqlite::Connection::open(repo.context.data_dir().join(reviewdb::DB_FILE))
        .unwrap()
        .execute_batch(sql)
        .unwrap();
}
