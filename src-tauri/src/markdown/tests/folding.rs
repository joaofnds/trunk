mod folded_lists;

use super::fixtures::{
    ChangedBlock, added, assert_has, assert_tag_balanced, changed, diff_md_context, items,
    list_doc, long_table, numbers_after, quoted, removed, task_list, two_line_rules, words,
};
use super::legibility::marks;
use folded_lists::{notes, numbers};

mod a_long_list {
    use super::folded_lists::with_the_tenth_item_edited;
    use super::*;

    #[test]
    fn keeps_every_item_in_the_full_copy() {
        let list = with_the_tenth_item_edited();

        assert_eq!(numbers_after("item", list.merged_copy()), numbers(0..=19));
    }

    #[test]
    fn folds_to_the_edited_item_and_the_lines_of_context_around_it() {
        let list = with_the_tenth_item_edited();

        let folded = list.folded_copy();
        assert_eq!(numbers_after("item", folded), numbers(7..=13));
        assert_eq!(notes(folded), 2, "{folded}");
        assert_tag_balanced(folded);
    }

    #[test]
    fn folds_each_split_column() {
        let list = with_the_tenth_item_edited();

        let before = list.folded_before.expect("the before column folds");
        let after = list.folded_after.expect("the after column folds");
        assert_eq!(numbers_after("item", &before), numbers(7..=13));
        assert_eq!(numbers_after("item", &after), numbers(7..=13));
        assert_has(&before, &removed("old"));
        assert_has(&after, &added("new"));
        assert_tag_balanced(&before);
        assert_tag_balanced(&after);
    }

    #[test]
    fn keeps_the_items_an_added_one_landed_between_in_the_before_column() {
        let before = items(20);
        let mut after = before.clone();
        after.insert(10, "- brand new".to_string());

        let list = changed(&before.join("\n"), &after.join("\n"));

        assert_has(&list.folded_after.unwrap(), "brand new");
        let before = list.folded_before.unwrap();
        assert_eq!(numbers_after("item", &before), numbers(9..=11));
        assert_tag_balanced(&before);
    }

    /// Items removed from the head put the edited one at another place on each side.
    #[test]
    fn folds_the_before_column_around_where_the_edited_item_was() {
        let before = items(20);
        let mut after = before[5..].to_vec();
        after[7] = "- item 12 edited".to_string();

        let list = changed(&before.join("\n"), &after.join("\n"));

        let before = list.folded_before.unwrap();
        assert_eq!(
            numbers_after("item", &before),
            [numbers(0..=7), numbers(9..=15)].concat()
        );
        assert_tag_balanced(&before);
    }

    #[test]
    fn folds_when_its_items_are_tasks() {
        let list = changed(&task_list("nine"), &task_list("NINE"));

        assert!(notes(list.folded_copy()) > 0);
        assert!(marks(list.folded_copy()) > 0);
    }

    #[test]
    fn folds_inside_a_quote() {
        let quote = changed(
            &quoted(&list_doc(20, 9, "old")),
            &quoted(&list_doc(20, 9, "new")),
        );

        assert!(quote.has_tints);
        assert_eq!(numbers_after("item", quote.folded_copy()), numbers(6..=12));
    }

    /// Each rule takes two lines, so the context reaches one rule back and two ahead.
    #[test]
    fn measures_the_context_in_lines_of_source() {
        let list = changed(
            &two_line_rules(" and the old clause"),
            &two_line_rules(" and the new clause"),
        );

        assert_eq!(numbers_after("rule", list.folded_copy()), numbers(1..=4));
        assert_has(list.folded_copy(), &added("new"));
        assert_eq!(notes(list.folded_copy()), 2);
    }
}

mod an_item_whose_markup_alone_changed {
    use super::*;

    #[test]
    fn stays_outside_the_context_of_another_edit() {
        let mut before = items(20);
        let mut after = before.clone();
        before[18] = "- **flagged** item 18".to_string();
        after[18] = "- flagged item 18".to_string();
        after[2] = "- item 2 CHANGED".to_string();

        let list = changed(&before.join("\n"), &after.join("\n"));

        assert_has(
            list.folded_copy(),
            r#"<li class="md-added">flagged item 18"#,
        );
    }

    #[test]
    fn stays_when_no_context_is_shown() {
        let linked = |edited: &str, host: &str| {
            list_doc(20, 10, edited)
                .replace("- item 0", &format!("- item 0 [x](http://{host}.example)"))
        };

        let rows = diff_md_context(&linked("old", "a"), &linked("new", "b"), 0).rows;

        let list = ChangedBlock::only_one_in(&rows);
        assert_has(list.folded_copy(), "http://b.example");
    }
}

mod a_long_table {
    use super::*;

    #[test]
    fn folds_by_row_and_keeps_its_sections() {
        let table = changed(&long_table("old"), &long_table("new"));

        let folded = table.folded_copy();
        assert_eq!(numbers_after("row", folded), numbers(7..=13));
        assert_has(folded, "<tbody>");
        assert_tag_balanced(folded);
    }

    #[test]
    fn keeps_its_header_row_above_the_rows_it_hides() {
        let table = changed(&long_table("old"), &long_table("new"));

        let (header, body) = table
            .folded_copy()
            .split_once("</thead>")
            .expect("a header");
        assert_eq!(words(header), "a b");
        assert_has(body, "7 rows hidden");
    }

    #[test]
    fn folds_nothing_when_its_header_row_alone_is_out_of_the_context() {
        let table = |text: &str| format!("| a | b |\n| --- | --- |\n| one | v |\n| two | {text} |");

        let rows = diff_md_context(&table("old"), &table("new"), 1).rows;

        assert_eq!(ChangedBlock::only_one_in(&rows).folded, None);
    }
}

mod has_no_folded_copy {
    use super::*;

    #[test]
    fn of_a_list_whose_every_item_is_within_the_context() {
        let list = changed(&list_doc(3, 2, "old"), &list_doc(3, 2, "new"));

        assert_eq!(list.folded, None);
    }

    #[test]
    fn of_a_paragraph() {
        let paragraph = changed("the quick fox", "the slow fox");

        assert_eq!(paragraph.folded, None);
    }
}
