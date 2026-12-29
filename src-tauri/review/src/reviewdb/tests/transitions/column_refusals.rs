use trunk_git::error::Code;

use crate::reviewdb::statements::Statements;
use crate::test_review::ReviewRepo;

pub(super) fn refusal_of(column: &str, value: &str) -> Code {
    let repo = ReviewRepo::empty();
    repo.comment("x");

    repo.refusal_of(|transaction, _| {
        transaction.run(&format!("UPDATE threads SET {column} = ?1"), [value])
    })
}
