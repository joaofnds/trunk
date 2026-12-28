mod lists;

use lists::kept_with_no_changed_line;

#[test]
fn a_container_with_nothing_to_keep_folds_nothing_rather_than_everything() {
    let list = "- one\n- two\n- three\n";

    assert_eq!(kept_with_no_changed_line(list, list), None);
}

#[test]
fn a_leaf_marked_as_changed_stays_though_no_changed_line_is_near() {
    let kept = kept_with_no_changed_line("- one\n- two\n- three\n", "- one\n- other\n- three\n");

    assert_eq!(kept, Some(vec![false, true, false]));
}

#[test]
fn a_table_whose_header_row_is_all_it_would_keep_folds_nothing() {
    let table = "| a |\n| - |\n| one |\n| two |\n";

    assert_eq!(kept_with_no_changed_line(table, table), None);
}
