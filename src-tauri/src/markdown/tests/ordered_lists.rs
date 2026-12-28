mod numbered;

use super::fixtures::{ChangedBlock, assert_has, changed, diff_md_context};
use numbered::{items_from, numbered};

#[test]
fn an_item_replaced_in_the_merged_copy_leaves_its_number_to_the_new_one() {
    let list = changed(
        "1. First\n2. Second\n3. Third",
        "1. First\n2. Metrics are flushed\n3. Third",
    );

    assert_eq!(
        numbered(list.merged_copy()),
        ["1 First", "2 Second", "2 Metrics are flushed", "3 Third"]
    );
}

#[test]
fn a_removed_item_takes_no_number_from_the_items_after_it() {
    let list = changed(
        "1. First\n2. Second\n3. Third\n4. Fourth",
        "1. First\n2. Third\n3. Fourth",
    );

    assert_eq!(
        numbered(list.merged_copy()),
        ["1 First", "2 Second", "2 Third", "3 Fourth"]
    );
}

#[test]
fn the_items_are_numbered_from_where_the_list_starts() {
    let list = changed("5. First\n6. Second", "5. First\n6. Second\n7. Third");

    assert_eq!(numbered(&list.after), ["5 First", "6 Second", "7 Third"]);
}

#[test]
fn an_edited_item_keeps_its_number_beside_its_marks() {
    let list = changed(
        "1. First\n2. The old way out",
        "1. First\n2. The new way out",
    );

    assert_has(&list.before, r#"<li value="2">The "#);
    assert_has(&list.after, r#"<li value="2">The "#);
}

#[test]
fn the_items_after_a_fold_keep_their_numbers() {
    let rows = diff_md_context(&items_from(3, "old"), &items_from(3, "new"), 1).rows;

    let list = ChangedBlock::only_one_in(&rows);

    assert_eq!(
        numbered(
            list.folded_after
                .as_deref()
                .expect("the after column folds")
        ),
        ["9 item 6", "10 item 7 new", "11 item 8"]
    );
}

#[test]
fn a_bulleted_item_carries_no_number() {
    let list = changed("- First\n- Second", "- First\n- Second\n- Third");

    assert_eq!(numbered(list.merged_copy()), [""; 0]);
}
