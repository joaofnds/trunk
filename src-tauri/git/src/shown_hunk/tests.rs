mod hunks;

use super::*;
use hunks::{hunk, line, rewrite_at, rewrite_of};

#[test]
fn a_hunk_matches_the_one_the_view_showed() {
    assert!(ShownHunk::of(&rewrite_at(20)).matches(&rewrite_at(20)));
}

#[test]
fn a_hunk_whose_new_side_moved_matches() {
    let mut moved = rewrite_at(20);
    moved.new_start = 21;
    moved.header = b"@@ -20,2 +21,2 @@\n".to_vec();

    assert!(ShownHunk::of(&rewrite_at(20)).matches(&moved));
}

#[test]
fn the_same_lines_at_another_old_start_do_not_match() {
    assert!(!ShownHunk::of(&rewrite_at(20)).matches(&rewrite_at(21)));
}

#[test]
fn a_hunk_holding_more_lines_than_shown_does_not_match() {
    let mut fewer = rewrite_at(20);
    fewer.lines.pop();

    assert!(!ShownHunk::of(&fewer).matches(&rewrite_at(20)));
}

#[test]
fn a_line_whose_origin_changed_does_not_match() {
    let mut flipped = rewrite_at(20);
    flipped.lines[1].origin = Origin::Context;

    assert!(!ShownHunk::of(&flipped).matches(&rewrite_at(20)));
}

#[test]
fn a_line_whose_content_changed_does_not_match() {
    let mut rewritten = rewrite_at(20);
    rewritten.lines[2].content = b"newer\n".to_vec();

    assert!(!ShownHunk::of(&rewritten).matches(&rewrite_at(20)));
}

#[test]
fn a_line_whose_bytes_changed_and_still_looks_the_same_does_not_match() {
    let ending_in = |byte: u8| {
        let mut rewrite = rewrite_at(20);
        rewrite.lines[2].content = vec![b'c', b'a', b'f', byte, b'\n'];

        rewrite
    };

    assert!(!ShownHunk::of(&ending_in(0xe8)).matches(&ending_in(0xe9)));
}

#[test]
fn one_line_split_in_two_does_not_match() {
    let whole = hunk(20, vec![line(Origin::Add, "a+b")]);
    let split = hunk(20, vec![line(Origin::Add, "a"), line(Origin::Add, "b")]);

    assert!(!ShownHunk::of(&whole).matches(&split));
}

#[test]
fn the_same_lines_of_another_file_do_not_match() {
    let (old, new) = (rewrite_of("a", 0o100_644), rewrite_of("b", 0o100_644));

    assert!(!ShownHunk::of(&old).matches(&new));
}

#[test]
fn the_same_text_turned_into_a_link_does_not_match() {
    let (file, link) = (rewrite_of("a", 0o100_644), rewrite_of("a", 0o120_000));

    assert!(!ShownHunk::of(&file).matches(&link));
}
