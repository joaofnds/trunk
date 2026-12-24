use super::{LineRange, Move, apply};
use crate::reviewdb::statements::Statements;
use crate::target::{Scope, Target};
use std::path::Path;

#[test]
fn a_move_another_follow_already_wrote_is_neither_written_nor_recorded_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = crate::reviewdb::open(dir.path()).unwrap();
    let written_on = "a".repeat(40);
    let id = store
        .write(|tx| {
            let review = crate::reviewdb::reviews::ensure_active(tx, Path::new("/repo"), 0)?;
            crate::reviewdb::threads::insert(
                tx,
                &review,
                crate::reviewdb::threads::NewThread {
                    text: "why four?".into(),
                    target: Target::Diff {
                        anchor: crate::anchor::Anchor {
                            commit_oid: written_on.clone(),
                            file_path: "a.txt".into(),
                            source: crate::anchor::Source::Diff,
                            side: crate::anchor::Side::New,
                            start_line: 4,
                            end_line: 4,
                        },
                        scope: Scope::Lines,
                    },
                    cached_excerpt: None,
                    delivery: crate::delivery::Delivery::Send,
                },
                0,
            )
        })
        .unwrap();
    let decided = [Move {
        id: id.clone(),
        from_oid: written_on,
        from: Some(LineRange { start: 4, end: 4 }),
        to_oid: "b".repeat(40),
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
