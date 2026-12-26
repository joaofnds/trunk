use super::*;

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

#[test]
fn the_changed_lines_are_each_added_and_deleted_line_by_its_place_in_the_hunk() {
    let hunk = &hunks_between(b"one\ntwo", b"one\nTWO")[0];

    assert_eq!(hunk.changed_lines(), [1, 3]);
}
