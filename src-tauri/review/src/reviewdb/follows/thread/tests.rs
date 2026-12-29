use trunk_git::commit_id::CommitId;

use super::{Move, apply};
use crate::reviewdb::statements::Statements;
use crate::test_review::{Comment, ReviewRepo, run_of};

#[test]
fn a_move_another_follow_already_wrote_is_neither_written_nor_recorded_again() {
    let repo = ReviewRepo::empty();
    let written_on = CommitId::repeating('a');
    let comment = Comment::saying("why four?").on_lines_in(written_on, "a.txt", 4..=4);
    let id = repo.submit(comment, 0);
    let lines = Some(run_of(4..=4).into());
    let decided = [Move {
        id: id.clone(),
        from_oid: written_on,
        from: lines,
        to_oid: CommitId::repeating('b'),
        to: lines,
        code_changed: false,
    }];

    let written = [1, 2].map(|now| {
        repo.store
            .write(|transaction| apply(transaction, &decided, now))
            .unwrap()
    });

    let recorded: i64 = repo
        .store
        .read(|connection| {
            connection.one(
                "SELECT count(*) FROM thread_follows WHERE thread_id = ?1",
                [&id],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!((written, recorded), ([1, 0], 1));
}
