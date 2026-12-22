use super::*;

fn an_anchor() -> Anchor {
    Anchor {
        commit_oid: "abc".to_string(),
        file_path: "src/a.rs".to_string(),
        source: Source::FullFile,
        side: Side::Old,
        start_line: 3,
        end_line: 9,
    }
}

#[test]
fn a_diff_anchor_maps_every_field_onto_a_column() {
    let cols = to_columns(&Target::Diff(&an_anchor()));

    assert_eq!(cols.kind, DIFF);
    assert_eq!(cols.commit_oid.as_deref(), Some("abc"));
    assert_eq!(cols.file_path.as_deref(), Some("src/a.rs"));
    assert_eq!(cols.source, Some("FullFile"));
    assert_eq!(cols.side, Some("Old"));
    assert_eq!(cols.start_line, Some(3));
    assert_eq!(cols.end_line, Some(9));
}

#[test]
fn a_commit_note_keeps_its_oid_and_no_line_range() {
    let cols = to_columns(&Target::Commit("deadbeef"));

    assert_eq!(cols.kind, COMMIT);
    assert_eq!(cols.commit_oid.as_deref(), Some("deadbeef"));
    assert_eq!(
        (cols.file_path, cols.start_line),
        (None, None),
        "a commit-level note has no code anchor",
    );
}

#[test]
fn an_unanchored_body_maps_to_the_none_kind() {
    assert_eq!(to_columns(&Target::None).kind, NONE);
}

/// Reads one anchor row back through `from_row`, with `start_line` set to
/// `stored`. The columns are laid out as `from_row` expects them, starting
/// at index 0.
fn read_back(stored: i64) -> Result<(Option<Anchor>, Option<String>), TrunkError> {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE a (kind TEXT, commit_oid TEXT, file_path TEXT, source TEXT,
                             side TEXT, start_line INTEGER, end_line INTEGER);",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO a VALUES ('diff', 'abc', 'src/a.rs', 'FullFile', 'Old', ?1, 9)",
        [stored],
    )
    .unwrap();

    conn.query_row("SELECT * FROM a", [], |row| Ok(from_row(row, 0)))
        .unwrap()
}

#[test]
fn a_line_number_that_fits_reads_back_unchanged() {
    let (anchor, _) = read_back(3).expect("a line number in range reads back");

    assert_eq!(anchor.expect("a diff anchor").start_line, 3);
}

/// Without the range check this wrapped: `4_294_967_299` truncates to 3, so
/// a corrupt row rendered a comment against a plausible-looking line rather
/// than reporting itself.
#[test]
fn a_line_number_too_large_for_a_line_number_is_a_corrupt_row() {
    let err = read_back(i64::from(u32::MAX) + 4).expect_err("out of range is refused");

    assert_eq!(err.code, Code::Store);
}

#[test]
fn a_negative_line_number_is_a_corrupt_row() {
    let err = read_back(-1).expect_err("a negative line number is refused");

    assert_eq!(err.code, Code::Store);
}
