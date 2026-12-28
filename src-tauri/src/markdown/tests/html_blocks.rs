use super::fixtures::{assert_has, changed, diff_rows, words};
use super::legibility::marks;
use crate::markdown::MarkdownRow;

#[test]
fn an_edited_block_shows_the_source_of_both_sides() {
    let block = changed("<examples>\n<foo>\n", "<examples>\n<bar>\n");

    assert_has(&words(&block.before), "foo");
    assert_has(&words(&block.after), "bar");
    assert!(!block.renders_identically);
}

#[test]
fn a_line_added_at_the_end_of_a_block_is_the_only_one_tinted() {
    let block = changed("<examples>\n<foo>\n", "<examples>\n<foo>\n<bar>\n");

    assert_eq!(marks(&block.before), 0, "{}", block.before);
    assert_eq!(marks(&block.after), 1, "{}", block.after);
}

#[test]
fn an_edited_block_is_colored_as_html() {
    let block = changed(
        "<details open>\nold\n</details>\n",
        "<details open>\nnew\n</details>\n",
    );

    assert_has(&block.after, "syn-");
}

#[test]
fn an_unchanged_block_is_colored_as_html() {
    let rows = diff_rows(
        "<details open>\n\npara\n",
        "<details open>\n\npara edited\n",
    );

    let [MarkdownRow::Unchanged { html, .. }, _] = rows.as_slice() else {
        panic!("an unchanged block first: {rows:?}");
    };

    assert_has(html, "syn-");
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
