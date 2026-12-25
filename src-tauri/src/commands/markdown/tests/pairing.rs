use super::fixtures::{assert_has, diff_md_ignoring_whitespace, diff_rows, kinds};
use crate::commands::markdown::MarkdownRow;
use std::fmt::Write as _;

fn row_kinds(before: &str, after: &str) -> String {
    kinds(&diff_rows(before, after))
}

#[test]
fn the_same_document_twice_is_all_unchanged() {
    let document = "# Title\n\nfirst para\n\nsecond para";

    assert_eq!(row_kinds(document, document), "UUU");
}

#[test]
fn an_edit_within_a_paragraph_is_one_changed_row() {
    assert_eq!(
        row_kinds(
            "intro\n\nold body text here",
            "intro\n\nold body text there"
        ),
        "UC"
    );
}

#[test]
fn a_paragraph_that_becomes_a_heading_is_removed_and_added() {
    assert_eq!(row_kinds("hello world", "# hello world"), "RA");
}

#[test]
fn an_edited_link_definition_marks_the_block_after_it() {
    let before = "[r]: http://old.example\n\nsee [the link][r] here";
    let after = "[r]: http://new.example\n\nsee [the link][r] here";

    assert_eq!(row_kinds(before, after), "C");
}

/// The highlighter once hung on nested quotes and on a fence of markdown.
#[test]
fn a_large_document_with_nested_quotes_and_a_markdown_fence_is_compared() {
    let mut before = String::new();
    let mut after = String::new();
    for i in 0..2000 {
        let _ = writeln!(before, "paragraph number {i}\n");
        let _ = writeln!(after, "paragraph number {}\n", i + 1);
    }
    after.push_str("> > > > > > > > deep\n\n```markdown\n**b** `c` mix\n```\n");

    assert!(!diff_rows(&before, &after).is_empty());
}

mod a_whole_block {
    use super::*;

    const SHORT: &str = "# Title\n\nkept para";
    const LONG: &str = "# Title\n\nkept para\n\nnew para";

    #[test]
    fn is_added_with_its_text() {
        let rows = diff_rows(SHORT, LONG);

        let [_, _, MarkdownRow::Added { html, .. }] = rows.as_slice() else {
            panic!("an added third row: {rows:?}");
        };
        assert_has(html, "new para");
    }

    #[test]
    fn is_removed_with_its_text() {
        let rows = diff_rows(LONG, SHORT);

        let [_, _, MarkdownRow::Removed { html, .. }] = rows.as_slice() else {
            panic!("a removed third row: {rows:?}");
        };
        assert_has(html, "new para");
    }

    #[test]
    fn added_in_the_middle_leaves_the_block_after_it_unchanged() {
        assert_eq!(
            row_kinds("# Title\n\npara\n\ntail", "# Title\n\npara\n\nnew\n\ntail"),
            "UUAU"
        );
    }

    #[test]
    fn removed_from_the_middle_leaves_the_block_after_it_unchanged() {
        assert_eq!(
            row_kinds("# Title\n\npara\n\nold\n\ntail", "# Title\n\npara\n\ntail"),
            "UURU"
        );
    }
}

/// An edit with changed lines on one side only once shifted every block after it.
mod an_edit_inside_a_list_leaves_the_block_after_it_unchanged {
    use super::*;

    const DOCUMENT: &str = "# Title\n\npara\n\n- one\n- two\n\ntail";

    #[test]
    fn when_an_item_is_added_at_the_head() {
        let after = DOCUMENT.replace("- one", "- prepended\n- one");

        assert_eq!(row_kinds(DOCUMENT, &after), "UUCU");
    }

    #[test]
    fn when_an_item_is_added_in_the_middle() {
        let after = DOCUMENT.replace("- two", "- inserted\n- two");

        assert_eq!(row_kinds(DOCUMENT, &after), "UUCU");
    }

    #[test]
    fn when_an_item_is_added_at_the_end() {
        let after = DOCUMENT.replace("- two", "- two\n- appended");

        assert_eq!(row_kinds(DOCUMENT, &after), "UUCU");
    }

    #[test]
    fn when_an_item_is_removed_from_the_head() {
        let before = DOCUMENT.replace("- one", "- doomed\n- one");

        assert_eq!(row_kinds(&before, DOCUMENT), "UUCU");
    }

    #[test]
    fn when_an_item_is_removed_from_the_middle() {
        let before = DOCUMENT.replace("- two", "- doomed\n- two");

        assert_eq!(row_kinds(&before, DOCUMENT), "UUCU");
    }

    #[test]
    fn when_an_item_is_removed_from_the_end() {
        let before = DOCUMENT.replace("- two", "- two\n- doomed");

        assert_eq!(row_kinds(&before, DOCUMENT), "UUCU");
    }

    /// The first item is the only line both sides share, and only with whitespace ignored,
    /// so nothing else can pair the two lists.
    #[test]
    fn when_only_ignoring_whitespace_pairs_the_two_lists() {
        let before = "# Title\n\npara\n\n- one\n\ntail";
        let after = "# Title\n\npara\n\n-   one\n- two\n\ntail";

        let diff = diff_md_ignoring_whitespace(before, after);

        assert_eq!(kinds(&diff.rows), "UUCU");
    }
}

#[test]
fn two_paragraphs_that_join_leave_the_one_after_them_unchanged() {
    assert_eq!(
        row_kinds("para1\n\npara2\n\npara3", "para1\npara2 edited\n\npara3"),
        "CRU"
    );
}
