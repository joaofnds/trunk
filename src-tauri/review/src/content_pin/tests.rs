use super::{ContentPin, TextFile};
use trunk_git::error::Code;

fn file(lines: &[&str]) -> String {
    lines.join("\n")
}

fn pinned(block: &str, ordinal: u32) -> ContentPin {
    ContentPin {
        file_path: "a.txt".to_owned(),
        block: block.to_owned(),
        ordinal,
        start_line: 1,
        end_line: 1,
    }
}

#[test]
fn a_block_still_in_the_file_resolves_to_its_line() {
    let text = file(&["one", "two", "three"]);

    assert_eq!(pinned("two", 0).line_in(&text), Some(2));
}

#[test]
fn a_block_no_longer_in_the_file_resolves_to_nothing() {
    let text = file(&["one", "three"]);

    assert_eq!(pinned("two", 0).line_in(&text), None);
}

#[test]
fn a_multi_line_block_matches_as_one_run_of_lines() {
    let text = file(&["a", "b", "c", "d"]);

    assert_eq!(pinned("b\nc", 0).line_in(&text), Some(2));
}

#[test]
fn the_ordinal_picks_which_occurrence_to_render_against() {
    let text = file(&["dup", "other", "dup"]);

    assert_eq!(pinned("dup", 1).line_in(&text), Some(3));
}

#[test]
fn the_first_of_two_twins_renders_at_its_own_line() {
    let text = file(&["dup", "other", "dup"]);

    assert_eq!(pinned("dup", 0).line_in(&text), Some(1));
}

#[test]
fn deleting_an_earlier_twin_is_not_stale() {
    let text = file(&["other", "dup"]);

    assert_eq!(pinned("dup", 1).line_in(&text), Some(2));
}

#[test]
fn deleting_the_anchored_occurrence_with_a_twin_alive_is_not_stale() {
    let text = file(&["dup", "other"]);

    assert_eq!(pinned("dup", 1).line_in(&text), Some(1));
}

#[test]
fn inserting_above_the_anchor_moves_the_resolved_line_and_is_not_stale() {
    let text = file(&["new", "one", "two"]);

    assert_eq!(pinned("two", 0).line_in(&text), Some(3));
}

/// comrak counts a lone CR as a line ending while `str::lines` is LF-only,
/// so a CRLF file would never match a block pinned from its own content
/// without normalising both sides.
#[test]
fn a_crlf_file_matches_its_own_pinned_block() {
    let text = "one\r\ntwo\r\nthree";

    assert_eq!(pinned("two", 0).line_in(text), Some(2));
}

#[test]
fn a_lone_cr_file_matches_its_own_pinned_block() {
    let text = "one\rtwo\rthree";

    assert_eq!(pinned("two", 0).line_in(text), Some(2));
}

fn refusal_of_lines(start: u32, end: u32) -> Code {
    let three_lines = TextFile {
        path: "a.txt",
        text: "one\ntwo\nthree\n",
    };

    three_lines.pin_lines(start, end).unwrap_err().code
}

#[test]
fn a_range_starting_at_line_zero_is_refused() {
    assert_eq!(refusal_of_lines(0, 1), Code::InvalidRange);
}

#[test]
fn a_range_ending_before_it_starts_is_refused() {
    assert_eq!(refusal_of_lines(3, 1), Code::InvalidRange);
}

#[test]
fn a_range_past_the_last_line_is_refused() {
    assert_eq!(refusal_of_lines(3, 4), Code::InvalidRange);
}

#[test]
fn pinning_a_blank_line_is_refused() {
    let err = (TextFile {
        path: "a.txt",
        text: "one\n\nthree\n",
    })
    .pin_lines(2, 2)
    .expect_err("a blank pin");

    assert_eq!(err.code, Code::InvalidRange);
}

/// `["", ""].join("\n")` is `"\n"`, whose `.lines()` is one empty line, not
/// two. A two-blank-line pin would otherwise match any single blank line.
#[test]
fn pinning_two_blank_lines_is_refused() {
    let err = (TextFile {
        path: "a.txt",
        text: "one\n\n\nfour\n",
    })
    .pin_lines(2, 3)
    .expect_err("a blank pin");

    assert_eq!(err.code, Code::InvalidRange);
}

#[test]
fn pinning_a_block_that_is_blank_only_at_its_edges_is_allowed() {
    let pin = (TextFile {
        path: "a.txt",
        text: "one\n\ntwo\n",
    })
    .pin_lines(1, 3)
    .expect("real content is pinnable");

    assert_eq!(pin.block, "one\n\ntwo");
}

#[test]
fn an_empty_file_holds_no_block() {
    assert_eq!(pinned("two", 0).line_in(""), None);
}
