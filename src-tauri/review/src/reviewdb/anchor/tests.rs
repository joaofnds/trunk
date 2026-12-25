use trunk_git::error::{Code, TrunkError};

use super::*;
use crate::reviewdb::statements::Statements;

fn an_anchor() -> Anchor {
    Anchor {
        commit_oid: CommitId::repeating('a'),
        lines: FileLines {
            file_path: "src/a.rs".to_string(),
            source: Source::FullFile,
            side: Side::Old,
            start_line: 3,
            end_line: 9,
        },
    }
}

#[test]
fn a_diff_anchor_maps_every_field_onto_a_column() {
    let target = Target::Diff {
        anchor: an_anchor(),
        scope: Scope::Lines,
    };

    let cols = Columns::of(&target);

    assert_eq!(cols.kind, Kind::Diff);
    assert_eq!(cols.commit_oid, Some("a".repeat(40)));
    assert_eq!(cols.file_path, Some("src/a.rs"));
    assert_eq!(cols.source, Some(&Source::FullFile));
    assert_eq!(cols.side, Some(&Side::Old));
    assert_eq!(cols.start_line, Some(3));
    assert_eq!(cols.end_line, Some(9));
}

#[test]
fn a_commit_note_keeps_its_oid_and_no_line_range() {
    let target = Target::Commit(CommitId::repeating('d'));

    let cols = Columns::of(&target);

    assert_eq!(cols.kind, Kind::Commit);
    assert_eq!(cols.commit_oid, Some("d".repeat(40)));
    assert_eq!(
        (cols.file_path, cols.start_line),
        (None, None),
        "a commit-level note has no code anchor",
    );
}

#[test]
fn a_thread_about_nothing_maps_to_the_none_kind() {
    assert_eq!(Columns::of(&Target::None).kind, Kind::None);
}

/// Reads one row's target back through `from_row`, as `select` spells the row.
fn read_row(select: &str) -> Result<Target, TrunkError> {
    let conn = rusqlite::Connection::open_in_memory().unwrap();

    conn.one(select, [], from_row)
}

fn read_lines_from(start_line: i64) -> Result<Target, TrunkError> {
    read_row(&format!(
        "SELECT 'diff' AS anchor_kind, '{}' AS commit_oid, 'src/a.rs' AS file_path,
                'FullFile' AS source, 'Old' AS side, {start_line} AS start_line, 9 AS end_line,
                0 AS whole_file",
        CommitId::repeating('a')
    ))
}

#[test]
fn a_line_number_that_fits_reads_back_unchanged() {
    let target = read_lines_from(3).expect("a line number in range reads back");

    assert_eq!(target.anchor().expect("a diff anchor").lines.start_line, 3);
}

#[test]
fn a_kind_this_build_does_not_know_is_a_corrupt_row() {
    let err = read_row("SELECT 'galaxy' AS anchor_kind").expect_err("an unknown kind is refused");

    assert_eq!(err.code, Code::Store);
}

#[test]
fn part_of_a_commit_id_is_a_corrupt_row() {
    let err = read_row("SELECT 'commit' AS anchor_kind, 'abc1234' AS commit_oid")
        .expect_err("part of an id names no commit");

    assert_eq!(err.code, Code::Store);
}

/// Without the range check this wrapped: `4_294_967_299` truncates to 3, so
/// a corrupt row rendered a comment against a plausible-looking line rather
/// than reporting itself.
#[test]
fn a_line_number_too_large_for_a_line_number_is_a_corrupt_row() {
    let err = read_lines_from(i64::from(u32::MAX) + 4).expect_err("out of range is refused");

    assert_eq!(err.code, Code::Store);
}

#[test]
fn a_negative_line_number_is_a_corrupt_row() {
    let err = read_lines_from(-1).expect_err("a negative line number is refused");

    assert_eq!(err.code, Code::Store);
}
