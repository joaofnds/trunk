use super::{Violation, violations};
use crate::commands::markdown::tests::fixtures::{ChangedBlock, added, removed};

fn pair(before: &str, after: &str) -> ChangedBlock {
    ChangedBlock {
        before: before.into(),
        after: after.into(),
        ..ChangedBlock::default()
    }
}

fn merged(before: &str, after: &str, merged: &str) -> ChangedBlock {
    ChangedBlock {
        merged: Some(merged.into()),
        ..pair(before, after)
    }
}

/// A list whose one added item is tinted, folded to `folded` in hunk mode.
fn folded_to(folded: &str) -> ChangedBlock {
    let full = r#"<ul><li class="md-added">a</li><li>b</li></ul>"#;

    ChangedBlock {
        folded: Some(folded.into()),
        has_tints: true,
        ..merged("<ul><li>b</li></ul>", full, full)
    }
}

mod passes {
    use super::*;

    #[test]
    fn a_word_mark() {
        let block = merged(
            &format!("<p>one {}</p>", removed("a")),
            &format!("<p>one {}</p>", added("b")),
            &format!("<p>one {}{}</p>", removed("a"), added("b")),
        );

        assert_eq!(violations(&block), []);
    }

    #[test]
    fn a_leaf_tint() {
        let tinted = r#"<ul><li class="md-added">x</li></ul>"#;
        let block = ChangedBlock {
            has_tints: true,
            ..merged("<ul></ul>", tinted, tinted)
        };

        assert_eq!(violations(&block), []);
    }

    #[test]
    fn a_block_that_says_both_sides_read_the_same() {
        let block = ChangedBlock {
            renders_identically: true,
            ..merged("<p>same</p>", "<p>same</p>", "<p>same</p>")
        };

        assert_eq!(violations(&block), []);
    }

    #[test]
    fn a_pair_whose_sides_differ() {
        let block = pair("<p>old text</p>", "<p>new text</p>");

        assert_eq!(violations(&block), []);
    }

    #[test]
    fn a_reflow_whose_merged_copy_marks_its_moved_line_break() {
        let block = ChangedBlock {
            renders_identically: true,
            ..merged(
                "<p>one two\nthree</p>",
                "<p>one\ntwo three</p>",
                &format!("<p>one {}{} three</p>", removed("two "), added(" two")),
            )
        };

        assert_eq!(violations(&block), []);
    }
}

mod reports {
    use super::*;

    #[test]
    fn a_block_with_nothing_that_says_it_changed() {
        let block = merged(
            "<p>one two three</p>",
            "<p>one two three</p>",
            "<p>one two three</p>",
        );

        assert_eq!(violations(&block), [Violation::Unmarked]);
    }

    #[test]
    fn a_pair_whose_sides_read_the_same() {
        let block = pair(
            "<ul><li><strong>x</strong> item</li></ul>",
            "<ul><li>x item</li></ul>",
        );

        assert_eq!(violations(&block), [Violation::Unmarked]);
    }

    #[test]
    fn prose_that_names_the_mark_classes() {
        let sees =
            |image: &str| format!("<p>the md-word-delete class marks removals, see {image}</p>");
        let block = merged(&sees("a.png"), &sees("b.png"), &sees("b.png"));

        assert_eq!(violations(&block), [Violation::Unmarked]);
    }

    #[test]
    fn an_empty_column() {
        let block = pair("<blockquote><ul><li>one</li></ul></blockquote>", "");

        assert_eq!(violations(&block), [Violation::EmptyColumn]);
    }

    #[test]
    fn a_blank_block_that_says_both_sides_read_the_same() {
        let block = ChangedBlock {
            renders_identically: true,
            ..pair("<p></p>", "<p></p>")
        };

        assert_eq!(violations(&block), [Violation::Unmarked]);
    }

    #[test]
    fn a_marked_merge_whose_columns_are_plain() {
        let block = merged(
            "<p>one a</p>",
            "<p>one b</p>",
            &format!("<p>one {}{}</p>", removed("a"), added("b")),
        );

        assert_eq!(violations(&block), [Violation::UnmarkedColumns]);
    }

    #[test]
    fn a_fold_that_hides_the_only_mark() {
        let block = folded_to("<ul><li>b</li></ul>");

        assert_eq!(violations(&block), [Violation::FoldedMarks]);
    }

    #[test]
    fn a_fold_that_empties_its_block() {
        let block = folded_to("<ul>\n\n</ul>");

        assert_eq!(
            violations(&block),
            [Violation::EmptiedFold, Violation::FoldedMarks]
        );
    }

    #[test]
    fn a_fold_that_leaves_only_its_note() {
        let block = folded_to(r#"<ul><li class="rendered-fold-note">2 items hidden</li></ul>"#);

        assert_eq!(
            violations(&block),
            [Violation::EmptiedFold, Violation::FoldedMarks]
        );
    }
}
