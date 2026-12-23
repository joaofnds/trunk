use super::fixtures::{added, assert_has, assert_lacks, changed, marked_text, removed, words};

#[test]
fn the_merged_copy_marks_the_word_that_changed() {
    let paragraph = changed("the quick brown fox", "the slow brown fox");

    assert_has(paragraph.merged_copy(), &removed("quick"));
    assert_has(paragraph.merged_copy(), &added("slow"));
}

#[test]
fn each_split_column_marks_its_own_side_of_the_change() {
    let paragraph = changed("the quick brown fox", "the slow brown fox");

    assert_eq!(words(&paragraph.before), "the quick brown fox");
    assert_has(&paragraph.before, &removed("quick"));
    assert_eq!(words(&paragraph.after), "the slow brown fox");
    assert_has(&paragraph.after, &added("slow"));
    assert!(paragraph.has_tints);
}

/// A git client's own documents are full of `rev=`, which inside an image address says only
/// which side is shown.
#[test]
fn a_changed_revision_in_prose_is_marked() {
    let paragraph = changed("Set rev=abc here", "Set rev=def here");

    assert_eq!(marked_text(paragraph.merged_copy()), ["rev=abc", "rev=def"]);
}

#[test]
fn a_changed_revision_in_inline_code_is_marked() {
    let paragraph = changed("`--rev=old` matters", "`--rev=new` matters");

    assert_eq!(
        marked_text(paragraph.merged_copy()),
        ["<code>--rev=old</code>", "<code>--rev=new</code>"]
    );
}

/// Without a mark to point at the change, the wash over the whole block is the only sign of
/// it, so the block must not claim to carry any.
mod keeps_the_wash {
    use super::*;

    #[track_caller]
    fn assert_washed(before: &str, after: &str) {
        let block = changed(before, after);

        assert_lacks(&block.before, "md-word");
        assert_lacks(&block.after, "md-word");
        assert!(!block.has_tints, "{block:?}");
    }

    #[test]
    fn over_a_full_rewrite() {
        assert_washed(
            "alpha beta gamma delta epsilon zeta",
            "one two three four five six",
        );
    }

    #[test]
    fn over_changed_code() {
        assert_washed("```rust\nlet x = 1;\n```", "```rust\nlet x = 2;\n```");
    }

    #[test]
    fn over_changed_code_in_a_quote() {
        assert_washed(
            "> text\n>\n> ```rust\n> let x = 1;\n> ```",
            "> text\n>\n> ```rust\n> let x = 2;\n> ```",
        );
    }

    #[test]
    fn over_a_reflow() {
        assert_washed(
            "one two three\nfour five six",
            "one two\nthree four five six",
        );
    }

    /// The tags of the heading change, so the marks would cover every word of it.
    #[test]
    fn over_a_heading_that_changed_its_level() {
        assert_washed("## a title", "### a title");
    }

    #[test]
    fn over_a_line_break_the_sanitizer_took_out() {
        assert_washed("line one<br>line two", "line one line two");
    }

    #[test]
    fn over_an_image_alone_in_its_paragraph() {
        assert_washed("![one](a.png)", "![two](a.png)");
    }
}

mod has_no_merged_copy {
    use super::*;

    #[test]
    fn of_a_full_rewrite() {
        let paragraph = changed(
            "alpha beta gamma delta epsilon zeta",
            "one two three four five six",
        );

        assert_eq!(paragraph.merged, None);
    }

    #[test]
    fn of_changed_code() {
        let code = changed("```rust\nlet x = 1;\n```", "```rust\nlet x = 2;\n```");

        assert_eq!(code.merged, None);
        assert_has(&code.before, "<pre>");
        assert_has(&code.after, "<pre>");
    }
}
