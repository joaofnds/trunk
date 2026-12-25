use super::fixtures::{ChangedBlock, added, assert_has, diff_rows, kinds, marked_text};
use crate::commands::markdown::MarkdownRow;

const DOCUMENT: &str = "---\nname: doc\ndescription: old summary\n---\n\n# Body\n\nsame para";

#[test]
fn a_changed_value_is_the_only_thing_marked() {
    let rows = diff_rows(DOCUMENT, &DOCUMENT.replace("old", "new"));

    let table = ChangedBlock::only_one_in(&rows);
    assert_eq!(kinds(&rows), "CUU");
    assert_has(&table.after, "<table");
    assert_has(&table.after, &added("new"));
    assert_eq!(marked_text(&table.after), ["new"]);
}

#[test]
fn nested_values_are_written_on_one_line() {
    let document =
        "---\nname: grill\nmetadata:\n  type: workflow\n  tags:\n    - a\n    - b\n---\n\nbody";

    let rows = diff_rows(document, document);

    let MarkdownRow::Unchanged { html, .. } = &rows[0] else {
        panic!("an unchanged table: {rows:?}");
    };

    assert_has(html, "<table");
    assert_has(html, "grill");
    assert_has(html, "type: workflow");
    assert_has(html, "[a, b]");
}

#[test]
fn invalid_yaml_is_left_out() {
    let document = "---\nfoo: [1, 2\n---\n\n# Body\n\npara";

    let rows = diff_rows(document, document);

    assert_eq!(kinds(&rows), "UU");
}
