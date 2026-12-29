use trunk_git::error::Code;

use super::*;
use crate::reviewdb::statements::Statements;

#[test]
fn a_stored_word_it_does_not_know_is_a_store_error() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();

    let read = connection.one("SELECT 'bogus'", [], |row| row.get::<_, ThreadState>(0));

    assert_eq!(read.unwrap_err().code, Code::Store);
}
