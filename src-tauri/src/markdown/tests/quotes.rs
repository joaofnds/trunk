mod legible;

use super::fixtures::{added, assert_has, assert_lacks, changed, quoted, removed};
use super::legibility::marks;

#[test]
fn an_edited_word_of_prose_is_marked() {
    let quote = changed("> hello there world", "> hello brave world");

    assert_has(quote.merged_copy(), &removed("there"));
    assert_has(quote.merged_copy(), &added("brave"));
    assert_lacks(&quote.before, "md-removed");
    assert_lacks(&quote.after, "md-added");
}

#[test]
fn an_edited_word_of_a_second_paragraph_is_marked() {
    let quote = changed("> one para\n>\n> two para", "> one para\n>\n> two EDITED");

    assert_has(quote.merged_copy(), &added("EDITED"));
}

#[test]
fn an_edited_item_of_a_quoted_list_is_marked() {
    let quote = changed(
        &quoted("- one\n- old two\n- three"),
        &quoted("- one\n- new two\n- three"),
    );

    assert_has(quote.merged_copy(), &removed("old"));
    assert_has(quote.merged_copy(), &added("new"));
}

#[test]
fn an_edited_item_alone_in_its_quoted_list_is_marked_inside_the_list() {
    let quote = changed("> - one", "> - ONE");

    let (outside, _) = quote.merged_copy().split_once("<ul>").expect("a list");
    assert_eq!(marks(outside), 0);
}

mod shows_both_sides {
    use super::legible::assert_legible;

    const LIST: &str = "> - one\n> - two";

    #[test]
    fn when_a_list_gains_a_paragraph() {
        assert_legible(LIST, "> - one\n> - two\n>\n> tail");
    }

    #[test]
    fn when_a_list_becomes_prose() {
        assert_legible(LIST, "> just prose now");
    }

    #[test]
    fn when_a_list_becomes_a_heading() {
        assert_legible(LIST, "> # heading");
    }

    #[test]
    fn when_prose_becomes_a_list() {
        assert_legible("> just prose", LIST);
    }

    #[test]
    fn when_a_list_becomes_an_image() {
        assert_legible(LIST, "> ![alt](img.png)");
    }

    #[test]
    fn when_an_image_becomes_a_list() {
        assert_legible("> ![alt](img.png)", LIST);
    }

    #[test]
    fn when_a_list_becomes_a_comment() {
        assert_legible(LIST, "> <!-- c -->");
    }
}

#[test]
fn a_quoted_list_that_became_a_table_has_no_merged_copy() {
    let quote = changed("> - one\n> - two\n> - three", "> | a |\n> | - |\n> | b |");

    assert_eq!(quote.merged, None);
}
