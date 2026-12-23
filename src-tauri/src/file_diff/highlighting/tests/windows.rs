use super::shown::{added, both_sides, deleted, highlighted, new_side, syntax_classes};
use crate::file_diff::highlighting::{MAX_SYNTAX_PARSE_LINES, SYNTAX_LOOKBACK_LINES};

const LET_LINE: &str = "let total = 1;";

/// A string that never closes, whose quote says nothing about whether it opens one or ends
/// one. Only a parse that reads this line colours the lines below it as a string.
const OPEN_STRING: &str = "let text = \"an unterminated string";

/// `count` lines of plain Rust.
fn rust_file(count: u32) -> String {
    vec![LET_LINE; count as usize].join("\n")
}

/// `count` lines of plain Rust, with the line numbered `at` reading `line`.
fn rust_file_with(count: u32, at: u32, line: &str) -> String {
    let mut lines = vec![LET_LINE; count as usize];
    lines[at as usize - 1] = line;
    lines.join("\n")
}

/// The classes of each line numbered in `shown`, when each is a hunk of its own.
fn classes_of<const N: usize>(shown: [u32; N], file: &str) -> [Vec<String>; N] {
    let hunks = shown.map(|lineno| vec![added(lineno, LET_LINE)]);
    let lines = highlighted("window.rs", hunks, new_side(file));
    let mut classes = lines.iter().map(|line| {
        syntax_classes(line)
            .into_iter()
            .map(str::to_owned)
            .collect()
    });
    std::array::from_fn(|_| classes.next().unwrap())
}

/// Whether a file of `count` added lines is colored to its last line.
fn colors_an_added_file_of(count: u32) -> bool {
    let whole = (1..=count).map(|lineno| added(lineno, LET_LINE)).collect();
    let lines = highlighted("window.rs", [whole], new_side(&rust_file(count)));
    is_code(&syntax_classes(lines.last().unwrap()))
}

fn is_code<S: AsRef<str>>(classes: &[S]) -> bool {
    classes.iter().any(|class| class.as_ref() == "syn-keyword")
}

mod what_opened_above_a_hunk {
    use super::*;

    #[test]
    fn a_comment_above_the_window_reaches_it() {
        let file = rust_file_with(600, 1, "/* an unterminated block comment");

        let [line] = classes_of([400], &file);

        assert_eq!(line, ["syn-comment"]);
    }

    #[test]
    fn a_string_inside_the_window_reaches_it() {
        let [line] = classes_of([400], &rust_file_with(600, 300, OPEN_STRING));

        assert!(line.contains(&"syn-string".to_owned()), "{line:?}");
    }

    #[test]
    fn a_string_near_the_top_does_not_reach_a_far_hunk() {
        let [_, far] = classes_of([3, 4_000], &rust_file_with(4_200, 1, OPEN_STRING));

        assert!(is_code(&far), "{far:?}");
        assert!(!far.contains(&"syn-string".to_owned()), "{far:?}");
    }

    #[test]
    fn a_string_reaches_a_hunk_whose_window_touches_the_one_above() {
        let below = 100 + SYNTAX_LOOKBACK_LINES + 1;

        let [_, second] = classes_of([100, below], &rust_file_with(below, 30, OPEN_STRING));

        assert!(second.contains(&"syn-string".to_owned()), "{second:?}");
    }

    #[test]
    fn a_string_stops_at_a_line_between_two_windows() {
        let below = 100 + SYNTAX_LOOKBACK_LINES + 2;

        let [_, second] = classes_of([100, below], &rust_file_with(below, 30, OPEN_STRING));

        assert!(is_code(&second), "{second:?}");
    }
}

#[test]
fn each_side_is_read_from_the_lines_it_shows() {
    let file = rust_file(1_000);

    let lines = highlighted(
        "window.rs",
        [vec![deleted(300, LET_LINE)], vec![added(900, LET_LINE)]],
        both_sides(&file, &file),
    );

    assert!(is_code(&syntax_classes(&lines[0])));
    assert!(is_code(&syntax_classes(&lines[1])));
}

mod in_a_file_longer_than_a_side_may_parse {
    use super::*;

    #[test]
    fn one_changed_line_is_colored() {
        let [line] = classes_of([6_000], &rust_file(6_200));

        assert!(is_code(&line), "{line:?}");
    }

    #[test]
    fn changes_at_both_ends_are_colored() {
        let [top, bottom] = classes_of([3, 6_000], &rust_file(6_200));

        assert!(is_code(&top), "{top:?}");
        assert!(is_code(&bottom), "{bottom:?}");
    }

    #[test]
    fn many_far_apart_changes_are_left_plain() {
        let shown: [u32; 40] = std::array::from_fn(|index| {
            u32::try_from(index + 1).expect("forty indices fit") * 1_000
        });

        let [first, ..] = classes_of(shown, &rust_file(40_000));

        assert_eq!(first, [] as [&str; 0]);
    }
}

#[test]
fn an_added_file_as_long_as_a_side_may_parse_is_colored() {
    assert!(colors_an_added_file_of(MAX_SYNTAX_PARSE_LINES));
}

#[test]
fn an_added_file_one_line_longer_is_left_plain() {
    assert!(!colors_an_added_file_of(MAX_SYNTAX_PARSE_LINES + 1));
}

/// Windows that overlap are read once, so a thousand hunks in a row cost a thousand
/// lines and not a thousand windows.
#[test]
fn a_thousand_hunks_in_a_row_are_colored() {
    let shown: [u32; 1_000] =
        std::array::from_fn(|index| u32::try_from(index + 1).expect("a thousand indices fit"));

    let classes = classes_of(shown, &rust_file(1_000));

    assert!(is_code(&classes[999]), "{:?}", classes[999]);
}
