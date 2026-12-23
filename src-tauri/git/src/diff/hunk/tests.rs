use super::*;

/// The hunks that turn `old` into `new`.
fn hunks_between(old: &[u8], new: &[u8]) -> Vec<Hunk> {
    let patch = git2::Patch::from_buffers(old, None, new, None, None).unwrap();

    hunks_of(&patch).unwrap()
}

#[test]
fn a_line_keeps_the_bytes_git_holds_for_it() {
    let hunks = hunks_between(b"", b"caf\xe9\n");

    assert_eq!(hunks[0].lines[0].content, b"caf\xe9\n");
}

#[test]
fn each_line_carries_its_origin_and_the_lines_it_is_on() {
    let hunks = hunks_between(b"kept\ngone\n", b"kept\ncome\n");

    assert_eq!(
        hunks[0].lines,
        [
            Line {
                origin: Origin::Context,
                content: b"kept\n".to_vec(),
                old_lineno: Some(1),
                new_lineno: Some(1)
            },
            Line {
                origin: Origin::Delete,
                content: b"gone\n".to_vec(),
                old_lineno: Some(2),
                new_lineno: None
            },
            Line {
                origin: Origin::Add,
                content: b"come\n".to_vec(),
                old_lineno: None,
                new_lineno: Some(2)
            },
        ]
    );
}

#[test]
fn a_note_that_a_side_ends_without_a_newline_is_on_no_line() {
    let hunks = hunks_between(b"", b"open");

    assert_eq!(
        hunks[0].lines[1],
        Line {
            origin: Origin::NoNewline,
            content: b"\n\\ No newline at end of file\n".to_vec(),
            old_lineno: None,
            new_lineno: None
        }
    );
}

#[test]
fn a_hunk_carries_its_header_and_the_lines_it_spans() {
    let hunk = &hunks_between(b"one\ntwo\n", b"one\n2\nthree\n")[0];

    assert_eq!(
        (
            hunk.header.as_slice(),
            hunk.old_start,
            hunk.old_lines,
            hunk.new_start,
            hunk.new_lines
        ),
        (b"@@ -1,2 +1,3 @@\n".as_slice(), 1, 2, 1, 3)
    );
}

/// A shown hunk rewriting "old" as "new" under one line of context, from `old_start`.
fn rewrite_at(old_start: u32) -> Hunk {
    let line = |origin, content: &[u8]| Line {
        origin,
        content: content.to_vec(),
        old_lineno: None,
        new_lineno: None,
    };

    Hunk {
        old_file: None,
        new_file: None,
        header: format!("@@ -{old_start},2 +{old_start},2 @@\n").into_bytes(),
        old_start,
        old_lines: 2,
        new_start: old_start,
        new_lines: 2,
        lines: vec![
            line(Origin::Context, b"before\n"),
            line(Origin::Delete, b"old\n"),
            line(Origin::Add, b"new\n"),
        ],
    }
}

mod is_shown_as {
    use super::*;

    #[test]
    fn holds_for_the_same_lines_from_the_same_old_line() {
        assert!(rewrite_at(20).is_shown_as(&rewrite_at(20)));
    }

    #[test]
    fn holds_for_a_hunk_whose_new_side_moved() {
        let mut moved = rewrite_at(20);
        moved.new_start = 21;
        moved.header = b"@@ -20,2 +21,2 @@\n".to_vec();

        assert!(moved.is_shown_as(&rewrite_at(20)));
    }

    #[test]
    fn fails_for_the_same_lines_from_another_old_line() {
        assert!(!rewrite_at(21).is_shown_as(&rewrite_at(20)));
    }

    #[test]
    fn fails_for_a_hunk_holding_more_lines_than_shown() {
        let mut fewer = rewrite_at(20);
        fewer.lines.pop();

        assert!(!rewrite_at(20).is_shown_as(&fewer));
    }

    #[test]
    fn fails_for_a_line_whose_origin_changed() {
        let mut flipped = rewrite_at(20);
        flipped.lines[1].origin = Origin::Context;

        assert!(!flipped.is_shown_as(&rewrite_at(20)));
    }

    #[test]
    fn fails_for_a_line_whose_bytes_changed() {
        let mut rewritten = rewrite_at(20);
        rewritten.lines[2].content = b"new\xff\n".to_vec();

        assert!(!rewritten.is_shown_as(&rewrite_at(20)));
    }
}

#[test]
fn the_changed_lines_are_each_added_and_deleted_line_by_its_place_in_the_hunk() {
    let hunk = &hunks_between(b"one\ntwo", b"one\nTWO")[0];

    assert_eq!(hunk.changed_lines(), [1, 3]);
}
