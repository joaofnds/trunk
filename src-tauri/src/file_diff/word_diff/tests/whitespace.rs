use super::emphasis::{all_emphasized, word_diff};
use super::lines::{add, del};

#[test]
fn a_space_added_at_the_end_is_marked_where_nothing_else_changed() {
    let lines = [del("let total = 1;\n"), add("let total = 1; \n")];

    let diff = word_diff(&lines);

    assert_eq!(all_emphasized(&lines, &diff.spans), [vec![], vec![" "]]);
}

#[test]
fn a_tab_removed_from_the_end_is_marked_where_nothing_else_changed() {
    let lines = [del("let total = 1;\t\n"), add("let total = 1;\n")];

    let diff = word_diff(&lines);

    assert_eq!(all_emphasized(&lines, &diff.spans), [vec!["\t"], vec![]]);
}

#[test]
fn an_indent_that_went_from_a_tab_to_spaces_is_marked_on_both_sides() {
    let lines = [del("\tlet total = 1;\n"), add("    let total = 1;\n")];

    let diff = word_diff(&lines);

    assert_eq!(
        all_emphasized(&lines, &diff.spans),
        [vec!["\t"], vec!["    "]]
    );
}

#[test]
fn a_deeper_indent_is_marked_for_what_it_gained() {
    let lines = [del("  }\n"), add("            }\n")];

    let diff = word_diff(&lines);

    assert_eq!(
        all_emphasized(&lines, &diff.spans),
        [vec![], vec!["          "]]
    );
}

#[test]
fn spaces_added_between_words_are_marked_where_they_were_added() {
    let lines = [del("name = 1  # old\n"), add("name  = 1 # old\n")];

    let diff = word_diff(&lines);

    assert_eq!(all_emphasized(&lines, &diff.spans), [vec![" "], vec![" "]]);
}

#[test]
fn a_blank_line_that_gained_spaces_is_marked() {
    let lines = [del("\n"), add("  \n")];

    let diff = word_diff(&lines);

    assert_eq!(all_emphasized(&lines, &diff.spans), [vec![], vec!["  "]]);
}

#[test]
fn a_changed_space_is_marked_beside_a_line_whose_words_changed() {
    let lines = [
        del("let total = sum(values);\n"),
        del("report(total);\n"),
        add("let total = sum(values, 2);\n"),
        add("report(total); \n"),
    ];

    let diff = word_diff(&lines);

    assert_eq!(
        all_emphasized(&lines, &diff.spans),
        [vec![], vec![], vec![", 2"], vec![" "]]
    );
}
