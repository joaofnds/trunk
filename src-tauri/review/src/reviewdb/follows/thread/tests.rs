mod fixtures;

use super::{LineRange, Move, apply};
use crate::reviewdb::statements::Statements;
use crate::reviewdb::{reviews, threads};
use fixtures::on_line_four;
use std::path::Path;
use trunk_git::commit_id::CommitId;

#[test]
fn a_move_another_follow_already_wrote_is_neither_written_nor_recorded_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = crate::reviewdb::open(dir.path()).unwrap();
    let written_on = CommitId::repeating('a');
    let id = store
        .write(|tx| {
            let review = reviews::ensure_active(tx, Path::new("/repo"), 0)?;
            threads::insert(tx, &review, on_line_four(written_on), 0)
        })
        .unwrap();
    let decided = [Move {
        id: id.clone(),
        from_oid: written_on,
        from: Some(LineRange { start: 4, end: 4 }),
        to_oid: CommitId::repeating('b'),
        to: Some(LineRange { start: 5, end: 5 }),
        code_changed: false,
    }];

    let first = store.write(|tx| apply(tx, &decided, 1)).unwrap();
    let second = store.write(|tx| apply(tx, &decided, 2)).unwrap();

    let recorded: i64 = store
        .read(|conn| {
            conn.one(
                "SELECT count(*) FROM thread_follows WHERE thread_id = ?1",
                [&id],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!((first, second, recorded), (1, 0, 1));
}
