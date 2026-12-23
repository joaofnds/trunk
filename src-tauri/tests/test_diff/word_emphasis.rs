use trunk_lib::file_diff::{DiffLine, DiffOrigin};

use crate::fixtures::edits::{assert_spans_cover, lines_of_edit};

fn emphasized(lines: &[DiffLine]) -> Vec<(DiffOrigin, &str)> {
    let mut words = Vec::new();
    for line in lines {
        for span in line.spans.iter().filter(|span| span.emphasized) {
            let word = &line.content[span.start as usize..span.end as usize];
            words.push((line.origin.clone(), word));
        }
    }
    words
}

#[test]
fn a_changed_word_is_emphasized_on_both_sides() {
    let lines = lines_of_edit("greet.txt", "hello world\n", "hello mars\n");

    assert_eq!(
        emphasized(&lines),
        [(DiffOrigin::Delete, "world"), (DiffOrigin::Add, "mars")]
    );
}

#[test]
fn a_changed_word_leaves_the_lines_around_it_plain() {
    let lines = lines_of_edit(
        "greet.txt",
        "before\nhello world\nafter\n",
        "before\nhello mars\nafter\n",
    );

    assert_eq!(
        emphasized(&lines),
        [(DiffOrigin::Delete, "world"), (DiffOrigin::Add, "mars")]
    );
}

#[test]
fn added_lines_that_replace_nothing_stay_plain() {
    let lines = lines_of_edit("lines.txt", "line1\n", "line1\nline2\nline3\n");

    assert_eq!(emphasized(&lines), []);
}

#[test]
fn a_line_over_500_characters_stays_plain() {
    let long = "a".repeat(600);

    let lines = lines_of_edit(
        "long.txt",
        &format!("{long} world\n"),
        &format!("{long} mars\n"),
    );

    assert_eq!(emphasized(&lines), []);
}

#[test]
fn a_line_with_no_word_left_stays_plain() {
    let lines = lines_of_edit("dissimilar.txt", "aaa bbb ccc\n", "xxx yyy zzz\n");

    assert_eq!(emphasized(&lines), []);
}

#[test]
fn spans_cover_a_line_counted_in_utf16_units() {
    let lines = lines_of_edit("cover.txt", "olá velho mundo 🎉\n", "olá novo mundo 🎉\n");

    assert_eq!(lines.len(), 2);
    assert_spans_cover(&lines[0]);
    assert_spans_cover(&lines[1]);
}
