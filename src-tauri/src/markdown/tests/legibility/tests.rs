mod blocks;

use super::{Violation, violations};
use crate::markdown::tests::fixtures::{ChangedBlock, added, image, removed};
use blocks::{folded_to, merged, pair};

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
    fn a_pair_whose_heading_changed_its_level() {
        let block = pair("<h2>a title</h2>", "<h3>a title</h3>");

        assert_eq!(violations(&block), []);
    }

    #[test]
    fn a_pair_whose_numbers_start_elsewhere() {
        let block = pair(
            r#"<ol><li value="1">one</li></ol>"#,
            r#"<ol><li value="5">one</li></ol>"#,
        );

        assert_eq!(violations(&block), []);
    }

    #[test]
    fn a_pair_whose_image_was_swapped() {
        let block = pair(&image("head", "old.png"), &image("working-tree", "new.png"));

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
    fn a_pair_whose_sides_look_the_same() {
        let block = pair(
            r#"<p>the <a href="old.md">wiki</a></p>"#,
            r#"<p>the <a href="new.md">wiki</a></p>"#,
        );

        assert_eq!(violations(&block), [Violation::Unmarked]);
    }

    #[test]
    fn a_pair_whose_image_comes_from_another_revision() {
        let block = pair(&image("head", "one.png"), &image("working-tree", "one.png"));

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
