use super::*;

fn file(lines: &[&str]) -> String {
    lines.join("\n")
}

#[test]
fn a_block_still_in_the_file_resolves_to_its_line() {
    let text = file(&["one", "two", "three"]);

    assert_eq!(find_block(&text, "two", 0), Some(2));
}

#[test]
fn a_block_no_longer_in_the_file_resolves_to_nothing() {
    let text = file(&["one", "three"]);

    assert_eq!(find_block(&text, "two", 0), None);
}

#[test]
fn a_multi_line_block_matches_as_one_run_of_lines() {
    let text = file(&["a", "b", "c", "d"]);

    assert_eq!(find_block(&text, "b\nc", 0), Some(2));
}

#[test]
fn the_ordinal_picks_which_occurrence_to_render_against() {
    let text = file(&["dup", "other", "dup"]);

    assert_eq!(find_block(&text, "dup", 1), Some(3));
}

/// Deleting an earlier twin leaves one occurrence, and the thread renders
/// against it rather than going stale: an edit elsewhere is not staleness.
#[test]
fn deleting_an_earlier_twin_is_not_stale() {
    let text = file(&["other", "dup"]);

    assert_eq!(find_block(&text, "dup", 1), Some(2));
}

/// The ratified bend of criterion 9: the occurrence the user anchored to is
/// gone, a byte-identical one survives, and no marker is raised. Staleness
/// is block presence alone.
#[test]
fn deleting_the_anchored_occurrence_with_a_twin_alive_is_not_stale() {
    let text = file(&["dup", "other"]);

    assert_eq!(find_block(&text, "dup", 1), Some(1));
}

#[test]
fn inserting_above_the_anchor_moves_the_resolved_line_and_is_not_stale() {
    let text = file(&["new", "one", "two"]);

    assert_eq!(find_block(&text, "two", 0), Some(3));
}

/// comrak counts a lone CR as a line ending while `str::lines` is LF-only,
/// so a CRLF file would never match a block pinned from its own content
/// without normalising both sides.
#[test]
fn a_crlf_file_matches_its_own_pinned_block() {
    let text = "one\r\ntwo\r\nthree";

    assert_eq!(find_block(text, "two", 0), Some(2));
}

#[test]
fn a_lone_cr_file_matches_its_own_pinned_block() {
    let text = "one\rtwo\rthree";

    assert_eq!(find_block(text, "two", 0), Some(2));
}

/// A one-line selection on a blank line yields an empty block. Without a
/// refusal the thread is stale the instant it is written, on a file nobody
/// touched, and nothing can ever clear it: an empty block occurs nowhere.
#[test]
fn pinning_a_blank_line_is_refused() {
    let err = pin_range("one\n\nthree\n", "a.txt", 2, 2).expect_err("a blank pin");

    assert_eq!(err.code, Code::InvalidRange);
}

/// `["", ""].join("\n")` is `"\n"`, whose `.lines()` is one empty line, not
/// two. A two-blank-line pin would otherwise match any single blank line.
#[test]
fn pinning_two_blank_lines_is_refused() {
    let err = pin_range("one\n\n\nfour\n", "a.txt", 2, 3).expect_err("a blank pin");

    assert_eq!(err.code, Code::InvalidRange);
}

#[test]
fn pinning_a_block_that_is_blank_only_at_its_edges_is_allowed() {
    let pin = pin_range("one\n\ntwo\n", "a.txt", 1, 3).expect("real content is pinnable");

    assert_eq!(pin.block, "one\n\ntwo");
}

#[test]
fn an_empty_file_holds_no_block() {
    assert_eq!(find_block("", "two", 0), None);
}
