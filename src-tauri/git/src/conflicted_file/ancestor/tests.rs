mod ancestors;
mod every_conflict;

use super::super::{DEFAULT_MARKER_SIZE, Sides, regions};
use ancestors::{ancestors, ancestors_in};
use every_conflict::assert_every_conflict_finds_the_base_git_writes_in_it;

#[test]
fn is_what_git_writes_between_the_sides_of_every_conflict() {
    assert_every_conflict_finds_the_base_git_writes_in_it();
}

#[test]
fn holds_the_lines_both_sides_replaced() {
    assert_eq!(
        ancestors([
            "top\nold\nbottom",
            "top\nmine\nbottom",
            "top\nyours\nbottom"
        ]),
        [Some(vec!["old"])]
    );
}

#[test]
fn holds_the_lines_of_each_conflict() {
    assert_eq!(
        ancestors([
            "one\n-\n-\n-\n-\nsix",
            "ONE\n-\n-\n-\n-\nSIX",
            "1\n-\n-\n-\n-\n6",
        ]),
        [Some(vec!["one"]), Some(vec!["six"])]
    );
}

#[test]
fn leaves_out_the_lines_git_merged() {
    assert_eq!(
        ancestors([
            "one\n-\n-\nfour\n-\n-\nseven",
            "one\nand a half\n-\n-\nmine\n-\n-\nseven",
            "one\n-\n-\nyours\n-\n-",
        ]),
        [Some(vec!["four"])]
    );
}

#[test]
fn holds_the_lines_one_side_deleted() {
    assert_eq!(
        ancestors(["top\nold\nbottom", "top\nbottom", "top\nyours\nbottom"]),
        [Some(vec!["old"])]
    );
}

#[test]
fn holds_the_line_one_side_replaced_where_the_other_deleted_its_copy() {
    let ancestor = "top\n}\n}\nbottom";
    let deleted = "top\n}\nbottom";
    let replaced = "top\n} // end\n}\nbottom";

    assert_eq!(
        [
            ancestors([ancestor, deleted, replaced]),
            ancestors([ancestor, replaced, deleted])
        ],
        [[Some(vec!["}"])], [Some(vec!["}"])]]
    );
}

#[test]
fn holds_the_blank_line_both_sides_replaced() {
    assert_eq!(
        ancestors(["top\n\nbottom", "top\nmine\nbottom", "top\nyours\nbottom"]),
        [Some(vec![""])]
    );
}

#[test]
fn is_empty_where_both_sides_inserted() {
    assert_eq!(
        ancestors(["top\nbottom", "top\nmine\nbottom", "top\nyours\nbottom"]),
        [Some(Vec::new())]
    );
}

#[test]
fn is_empty_where_the_base_is() {
    assert_eq!(ancestors(["", "mine\n", "yours\n"]), [Some(Vec::new())]);
}

#[test]
fn holds_the_last_line_where_one_side_only_dropped_its_newline() {
    assert_eq!(
        ancestors(["top\nlast\n", "top\nlast\nmore\n", "top\nlast"]),
        [Some(vec!["last"])]
    );
}

#[test]
fn is_found_after_an_edit_took_the_final_newline_out_of_the_file() {
    let sides = Sides {
        ours: "top\n",
        theirs: "top\nyours\n",
    };
    let working = "top\n<<<<<<< HEAD\n=======\nyours\n>>>>>>> topic";
    let regions = regions(sides, working, DEFAULT_MARKER_SIZE).unwrap();

    assert_eq!(ancestors_in(&regions, "top\nold\n"), [Some(vec!["old"])]);
}
