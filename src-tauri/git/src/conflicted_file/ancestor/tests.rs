use super::*;

const REPLACED: &str =
    "top\n<<<<<<< HEAD\nmine\n||||||| base\nold\n=======\nyours\n>>>>>>> topic\nbottom";

/// The ancestor's lines at the first conflict of `working`, shown as "mine" over "yours".
fn first_ancestor<'a>(working: &'a str, ancestor: &str) -> Option<Vec<&'a str>> {
    let shown = ShownConflict {
        ordinal: 0,
        ours: &["mine".to_owned()],
        theirs: &["yours".to_owned()],
    };

    marked_ancestor(working, 7, shown, ancestor)
}

#[test]
fn holds_the_lines_both_sides_replaced() {
    assert_eq!(
        first_ancestor(REPLACED, "top\nold\nbottom"),
        Some(vec!["old"])
    );
}

#[test]
fn holds_the_blank_line_both_sides_replaced() {
    let working = "top\n<<<<<<< HEAD\nmine\n||||||| base\n\n=======\nyours\n>>>>>>> topic\nbottom";

    assert_eq!(first_ancestor(working, "top\n\nbottom"), Some(vec![""]));
}

#[test]
fn is_empty_where_both_sides_inserted() {
    let working = "top\n<<<<<<< HEAD\nmine\n||||||| base\n=======\nyours\n>>>>>>> topic\nbottom";

    assert_eq!(first_ancestor(working, "top\nbottom"), Some(Vec::new()));
}

#[test]
fn is_unknown_where_git_marked_no_base() {
    let working = "top\n<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> topic\nbottom";

    assert_eq!(first_ancestor(working, "top\nbottom"), None);
}

#[test]
fn is_unknown_where_the_marked_bases_do_not_give_back_the_indexed_file() {
    assert_eq!(first_ancestor(REPLACED, "top\nold\nmoved\nbottom"), None);
}

#[test]
fn is_unknown_where_the_conflict_has_other_sides_now() {
    let shown = ShownConflict {
        ordinal: 0,
        ours: &["mine, before an edit".to_owned()],
        theirs: &["yours".to_owned()],
    };

    assert_eq!(
        marked_ancestor(REPLACED, 7, shown, "top\nold\nbottom"),
        None
    );
}

#[test]
fn is_unknown_past_the_last_conflict() {
    let shown = ShownConflict {
        ordinal: 1,
        ours: &["mine".to_owned()],
        theirs: &["yours".to_owned()],
    };

    assert_eq!(
        marked_ancestor(REPLACED, 7, shown, "top\nold\nbottom"),
        None
    );
}
