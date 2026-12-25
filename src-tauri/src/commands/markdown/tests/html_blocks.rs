use super::fixtures::{assert_has, changed, diff_rows, words};
use crate::commands::markdown::MarkdownRow;

// The sanitizer leaves nothing of an unknown element, so a block of one is shown as source.

#[test]
fn an_edited_block_shows_the_source_of_both_sides() {
    let block = changed("<examples>\n<foo>\n", "<examples>\n<bar>\n");

    assert_has(&words(&block.before), "foo");
    assert_has(&words(&block.after), "bar");
    assert!(!block.renders_identically);
}

#[test]
fn an_added_block_shows_its_source() {
    let rows = diff_rows("intro\n", "intro\n\n<details>\n<summary>hi</summary>\n");

    let [_, MarkdownRow::Added { html, .. }] = rows.as_slice() else {
        panic!("an added block: {rows:?}");
    };
    assert_ne!(words(html), "");
}

#[test]
fn an_unchanged_block_shows_its_source() {
    let rows = diff_rows("<keep>\n\npara\n", "<keep>\n\npara edited\n");

    let [MarkdownRow::Unchanged { html, .. }, _] = rows.as_slice() else {
        panic!("an unchanged block first: {rows:?}");
    };
    assert_ne!(words(html), "");
}
