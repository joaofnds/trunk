use super::shown::{added, both_sides, context, deleted, highlighted, new_side, syntax_classes};
use crate::file_diff::side_content::SideContent;

#[test]
fn a_hunk_that_starts_inside_a_string_is_colored_by_the_file_above_it() {
    let file = concat!(
        "fn build_sql() -> String {\n",
        "    let sql = \"SELECT *\n",
        "FROM t\";\n",
        "    let mut stmt = sql;\n",
        "    stmt\n",
        "}\n",
    );

    let lines = highlighted(
        "example.rs",
        [vec![
            context(3, "FROM t\";"),
            added(4, "    let mut stmt = sql;"),
        ]],
        both_sides(file, file),
    );

    assert!(syntax_classes(&lines[0]).contains(&"syn-string"));
    assert!(syntax_classes(&lines[1]).contains(&"syn-keyword"));
}

#[test]
fn a_comment_a_deleted_line_opens_does_not_reach_the_added_line() {
    let lines = highlighted(
        "combo.rs",
        [vec![
            deleted(2, "    let x = 1; /*"),
            added(2, "    let y = 2;"),
        ]],
        both_sides(
            "fn main() {\n    let x = 1; /*\n}\n",
            "fn main() {\n    let y = 2;\n}\n",
        ),
    );

    let classes = syntax_classes(&lines[1]);
    assert!(classes.contains(&"syn-keyword"), "{classes:?}");
    assert!(!classes.contains(&"syn-comment"), "{classes:?}");
}

#[test]
fn a_string_that_opens_and_closes_between_two_hunks_does_not_reach_the_second() {
    let file = concat!(
        "fn main() {\n",
        "    let a = 1;\n",
        "    let sql = \"SELECT * FROM t\n",
        "WHERE x = 1\";\n",
        "    let mut z = 9;\n",
        "}\n",
    );

    let lines = highlighted(
        "gap.rs",
        [
            vec![context(2, "    let a = 1;")],
            vec![context(5, "    let mut z = 9;")],
        ],
        both_sides(file, file),
    );

    let classes = syntax_classes(&lines[1]);
    assert!(classes.contains(&"syn-keyword"), "{classes:?}");
    assert!(!classes.contains(&"syn-string"), "{classes:?}");
}

#[test]
fn a_side_that_could_not_be_read_leaves_only_the_changed_words() {
    let lines = highlighted(
        "missing.rs",
        [vec![deleted(1, "let x = 1;"), added(1, "let y = 1;")]],
        SideContent::none(),
    );

    assert_eq!(syntax_classes(&lines[0]), [] as [&str; 0]);
    assert_eq!(syntax_classes(&lines[1]), [] as [&str; 0]);
    assert!(lines[0].spans.iter().any(|span| span.emphasized));
    assert!(lines[1].spans.iter().any(|span| span.emphasized));
}

/// A checkin filter, or a write between the two reads, makes a diff line differ from
/// the line the file holds.
#[test]
fn a_line_that_differs_from_its_file_is_the_only_one_left_plain() {
    let lines = highlighted(
        "drift.rs",
        [vec![added(2, "    let x = 1;"), added(3, "    let z = 2;")]],
        new_side("fn main() {\n    let x = 1;\n    let y = 2;\n}\n"),
    );

    assert!(syntax_classes(&lines[0]).contains(&"syn-keyword"));
    assert_eq!(syntax_classes(&lines[1]), [] as [&str; 0]);
}
