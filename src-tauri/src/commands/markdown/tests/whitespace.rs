use super::fixtures::{
    ChangedBlock, changed, diff_md, diff_md_ignoring_whitespace, diff_rows, kinds, words,
};

mod a_rewrapped_paragraph {
    use super::*;

    const BEFORE: &str = "the quick brown fox\njumps over the lazy dog";
    const AFTER: &str = "the quick brown fox jumps over\nthe lazy dog";

    #[test]
    fn is_a_changed_row_as_the_source_diff_shows_it() {
        assert_eq!(kinds(&diff_rows(BEFORE, AFTER)), "C");
    }

    #[test]
    fn says_it_reads_the_same() {
        let paragraph = changed(BEFORE, AFTER);

        assert!(paragraph.renders_identically, "{paragraph:?}");
        assert!(!paragraph.has_tints, "{paragraph:?}");
    }
}

#[test]
fn an_edited_word_never_says_it_reads_the_same() {
    let paragraph = changed("the quick fox", "the slow fox");

    assert!(!paragraph.renders_identically, "{paragraph:?}");
}

#[test]
fn an_edit_to_the_markup_alone_never_says_it_reads_the_same() {
    let paragraph = changed(
        "compare **the baseline** first",
        "compare the baseline first",
    );

    assert!(!paragraph.renders_identically, "{paragraph:?}");
}

mod when_whitespace_is_ignored {
    use super::*;

    #[test]
    fn a_line_that_lost_its_spaces_is_unchanged() {
        let diff = diff_md_ignoring_whitespace("foo bar\n\nother para", "foobar\n\nother para");

        assert_eq!(kinds(&diff.rows), "UU");
        assert!(diff.whitespace_only);
    }

    #[test]
    fn an_edited_word_is_shown_in_its_original_line() {
        let diff = diff_md_ignoring_whitespace("the quick fox\n\nctx", "the  slow fox\n\nctx");

        let paragraph = ChangedBlock::only_one_in(&diff.rows);
        assert_eq!(words(&paragraph.after), "the slow fox");
        assert!(!diff.whitespace_only);
    }
}

#[test]
fn a_line_that_lost_its_spaces_changed_when_whitespace_counts() {
    let rows = diff_rows("foo bar\n\nother para", "foobar\n\nother para");

    assert_ne!(kinds(&rows), "UU");
}

mod whitespace_only {
    use super::*;

    #[test]
    fn is_said_of_an_added_blank_line() {
        let diff = diff_md("first para\n\nsecond para", "first para\n\n\nsecond para");

        assert_eq!(kinds(&diff.rows), "UU");
        assert!(diff.whitespace_only);
    }

    #[test]
    fn is_said_of_changed_line_endings() {
        let diff = diff_md("alpha\r\n\r\nbeta", "alpha\n\nbeta");

        assert_eq!(kinds(&diff.rows), "UU");
        assert!(diff.whitespace_only);
    }

    #[test]
    fn is_said_of_a_blank_line_added_to_a_document_that_renders_nothing() {
        let link = "[ref]: https://example.com\n";

        let diff = diff_md(link, &format!("{link}\n"));

        assert!(diff.whitespace_only);
    }

    #[test]
    fn is_never_said_of_an_edit_that_renders_nothing() {
        let diff = diff_md(
            "[ref]: https://old.example.com\n",
            "[ref]: https://new.example.com\n",
        );

        assert!(!diff.whitespace_only);
    }

    #[test]
    fn is_never_said_of_the_same_document_twice() {
        let document = "# Title\n\npara";

        assert!(!diff_md(document, document).whitespace_only);
    }
}

/// The parser ends a line at a lone carriage return, which `str::lines` does not, so the
/// two once disagreed on where a block was.
#[test]
fn a_document_of_lone_carriage_returns_splits_into_its_paragraphs() {
    assert_eq!(kinds(&diff_rows("", "para one\r\rpara two")), "AA");
}
