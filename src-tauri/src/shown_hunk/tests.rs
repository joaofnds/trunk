use super::*;
use trunk_git::diff::Line;

fn line(origin: Origin, content: &str) -> Line {
    Line {
        origin,
        content: content.as_bytes().to_vec(),
        old_lineno: None,
        new_lineno: None,
    }
}

fn hunk(old_start: u32, lines: Vec<Line>) -> Hunk {
    Hunk {
        old_file: None,
        new_file: None,
        header: Vec::new(),
        old_start,
        old_lines: 0,
        new_start: 0,
        new_lines: 0,
        lines,
    }
}

fn rewrite_at(old_start: u32) -> Hunk {
    hunk(
        old_start,
        vec![
            line(Origin::Context, "before\n"),
            line(Origin::Delete, "old\n"),
            line(Origin::Add, "new\n"),
        ],
    )
}

fn shown(hunk: &Hunk) -> ShownHunk {
    ShownHunk {
        old_start: hunk.old_start,
        fingerprint: hunk_fingerprint(hunk),
    }
}

#[test]
fn a_hunk_matches_the_one_the_view_showed() {
    assert!(shown(&rewrite_at(20)).matches(&rewrite_at(20)));
}

#[test]
fn the_same_lines_at_another_old_start_do_not_match() {
    assert!(!shown(&rewrite_at(20)).matches(&rewrite_at(21)));
}

#[test]
fn a_hunk_holding_more_lines_than_shown_does_not_match() {
    let mut fewer = rewrite_at(20);
    fewer.lines.pop();

    assert!(!shown(&fewer).matches(&rewrite_at(20)));
}

#[test]
fn a_line_whose_origin_changed_does_not_match() {
    let mut flipped = rewrite_at(20);
    flipped.lines[1].origin = Origin::Context;

    assert!(!shown(&flipped).matches(&rewrite_at(20)));
}

#[test]
fn a_line_whose_content_changed_does_not_match() {
    let mut rewritten = rewrite_at(20);
    rewritten.lines[2].content = b"newer\n".to_vec();

    assert!(!shown(&rewritten).matches(&rewrite_at(20)));
}
