use super::fixtures::{diff_md, diff_rows, outline};
use crate::commands::markdown::MarkdownRow;

#[test]
fn a_block_covers_its_source_lines_from_the_first_line_of_the_file() {
    let document = "# Title\n\nline one\nline two\nline three";

    let rows = diff_rows(document, document);

    assert_eq!(outline(&rows), ["U 1-1", "U 3-5"]);
}

#[test]
fn every_kind_of_row_carries_its_lines() {
    let rows = diff_rows(
        "# Title\n\nold body\n\nkept para\n\n- old item",
        "# Title\n\nnew body\n\nkept para\n\ntail para",
    );

    assert_eq!(
        outline(&rows),
        ["U 1-1", "C 3-3", "U 5-5", "R 7-7 at 7", "A 7-7"]
    );
}

#[test]
fn a_removed_block_sits_at_the_line_that_took_its_place() {
    let rows = diff_rows("a\n\nGONE\n\nb", "a\n\nb");

    assert_eq!(outline(&rows), ["U 1-1", "R 3-3 at 3", "U 3-3"]);
}

#[test]
fn a_block_removed_from_the_end_sits_past_the_last_line() {
    let rows = diff_rows("a\n\nGONE\n", "a\n");

    assert_eq!(outline(&rows), ["U 1-1", "R 3-3 at 2"]);
}

/// The second paragraph has no changed line, so it once came out as unchanged beside the
/// block that had taken its text.
#[test]
fn a_paragraph_joined_into_the_one_above_is_removed() {
    let rows = diff_rows("para1\n\npara2", "para1\npara2");

    assert_eq!(outline(&rows), ["C 1-2", "R 3-3 at 2"]);
}

#[test]
fn a_paragraph_split_off_the_one_above_is_added() {
    let rows = diff_rows("para1\npara2", "para1\n\npara2");

    assert_eq!(outline(&rows), ["C 1-1", "A 3-3"]);
}

#[test]
fn a_diff_names_the_lines_of_the_after_side_that_changed() {
    let diff = diff_md(
        "# Title\n\nold body\n\nkept para",
        "# Title\n\nnew body\n\nkept para",
    );

    assert_eq!(diff.changed_lines, [3]);
}

#[test]
fn an_unchanged_row_names_the_kind_of_its_block() {
    let rows = diff_rows("# Title", "# Title");

    let [MarkdownRow::Unchanged { block_kind, .. }] = rows.as_slice() else {
        panic!("one unchanged row: {rows:?}");
    };
    assert_eq!(block_kind, "heading");
}
