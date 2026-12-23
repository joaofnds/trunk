use super::fixtures::{
    ChangedBlock, added, assert_has, assert_lacks, changed, marked_text, removed,
};

fn one_cell_edited() -> ChangedBlock {
    changed(
        "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |",
        "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 99 |",
    )
}

#[test]
fn an_edited_cell_is_the_only_thing_marked_in_each_column() {
    let table = one_cell_edited();

    assert_eq!(marked_text(&table.before), ["4"]);
    assert_eq!(marked_text(&table.after), ["99"]);
    assert_lacks(&table.before, "md-removed");
    assert_lacks(&table.after, "md-added");
}

#[test]
fn the_merged_copy_is_one_table_with_both_marks() {
    let table = one_cell_edited();

    assert_eq!(table.merged_copy().matches("<table").count(), 1);
    assert_has(table.merged_copy(), &removed("4"));
    assert_has(table.merged_copy(), &added("99"));
}

/// A row rendered on its own brings the tags of the section around it.
#[test]
fn an_edited_header_stays_in_one_header_section() {
    let table = changed(
        "| old head | b |\n|---|---|\n| 1 | 2 |",
        "| new head | b |\n|---|---|\n| 1 | 2 |",
    );

    assert_eq!(table.after.matches("<thead").count(), 1, "{}", table.after);
    assert_has(&table.after, &added("new"));
}

#[test]
fn a_rewritten_row_is_tinted_whole() {
    let table = changed(
        "| quick brown fox jumps | keep |\n|---|---|\n| 1 | 2 |",
        "| totally different words here | keep |\n|---|---|\n| 1 | 2 |",
    );

    assert_has(&table.after, r#"<tr class="md-added">"#);
    assert_lacks(&table.after, "data-sourcepos");
}

mod a_removed_row {
    use super::*;

    #[test]
    fn sits_in_the_body_beside_the_row_that_replaced_it() {
        let table = changed("| a |\n| - |\n| x |", "| a |\n| - |\n| Y |");

        let (_, body) = table.merged_copy().split_once("<tbody>").expect("a body");
        assert_has(body, "md-removed");
    }

    #[test]
    fn stays_out_of_the_header_when_it_was_the_only_one() {
        let table = changed(
            "| h1 | h2 |\n|---|---|\n| a | b |",
            "| h1 | h2 |\n|---|---|",
        );

        let (header, body) = table
            .merged_copy()
            .split_once("</thead>")
            .expect("a header");
        assert_lacks(header, "md-removed");
        assert_has(body, "md-removed");
    }
}
