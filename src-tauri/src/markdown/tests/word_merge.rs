mod merges;

use super::fixtures::{added, assert_has, assert_lacks, marked_text, removed};
use crate::markdown::word_merge::{html_token_merge, is_balanced, strip_asset_rev};
use merges::merge;

#[test]
fn only_the_changed_words_are_marked() {
    let merged = merge("the quick brown fox", "the slow brown fox");

    assert_eq!(
        merged,
        format!("the {} {} brown fox", removed("quick"), added("slow"))
    );
}

#[test]
fn a_rewritten_sentence_is_one_removal_and_one_addition() {
    let merged = merge(
        "<p>A question about the state of work gets the position now, never the story of how it got there.</p>",
        "<p>Every reply states the position now, never the story of how it got there.</p>",
    );

    assert_eq!(
        marked_text(&merged),
        [
            "A question about the state of work gets",
            "Every reply states"
        ]
    );
}

#[test]
fn an_addition_stands_apart_from_the_removal_before_it() {
    let merged = merge(
        "<p>Retelling the card is the failure this style exists to stop, every time.</p>",
        "<p>Retelling the record to prove the work is the failure this style exists to stop, every time.</p>",
    );

    assert_lacks(&merged, "</del><ins");
}

#[test]
fn no_space_is_added_between_marks_in_code() {
    let merged = merge(
        "<li><p>compute the total</p>\n<pre><code>let x = one();\n</code></pre>\n</li>",
        "<li><p>compute the total</p>\n<pre><code>let x = uno();\n</code></pre>\n</li>",
    );

    let marks = [removed("<code>one();</code>"), added("<code>uno();</code>")];
    assert_has(&merged, &marks.concat());
}

#[test]
fn a_word_that_loses_its_bold_is_removed_and_added() {
    let merged = merge(
        "<strong>quick brown</strong>",
        "<strong>quick</strong> brown",
    );

    assert_has(&merged, "<strong>quick</strong>");
    assert_has(&merged, "md-word-delete");
    assert_has(&merged, "md-word-add");
}

#[test]
fn removed_inline_code_stays_code() {
    let merged = merge("keep <code>foo</code> tail", "keep tail");

    assert_eq!(marked_text(&merged), ["<code>foo</code> "]);
}

#[test]
fn text_the_author_struck_through_is_no_removal() {
    let merged = merge("kept <del>gone</del> here", "kept <del>gone</del> there");

    assert_has(&merged, "<del>gone</del>");
    assert_eq!(marked_text(&merged), ["here", "there"]);
}

mod marks_inside_the_elements_it_adds_or_removes {
    use super::*;

    #[test]
    fn when_an_inner_item_is_added() {
        let merged = merge(
            "<li>outer\n<ul>\n<li>first</li>\n</ul>\n</li>",
            "<li>outer\n<ul>\n<li>first</li>\n<li>second</li>\n</ul>\n</li>",
        );

        assert_has(&merged, &format!("<li>{}</li>", added("second")));
    }

    #[test]
    fn when_an_inner_item_is_removed_before_another() {
        let merged = merge(
            "<li>outer\n<ul>\n<li>first</li>\n<li>second</li>\n</ul>\n</li>",
            "<li>outer\n<ul>\n<li>second</li>\n</ul>\n</li>",
        );

        assert_has(&merged, &format!("<li>{}</li>", removed("first")));
        assert_has(&merged, "<li>second</li>");
    }

    #[test]
    fn when_an_edited_item_gains_a_paragraph_of_its_own() {
        let merged = merge(
            "<li>two words here</li>",
            "<li>\n<p>two words there</p>\n</li>",
        );

        assert_eq!(marked_text(&merged), ["here", "there"]);
    }
}

mod refuses_to_merge {
    use super::*;

    #[test]
    fn two_versions_with_nothing_to_mark() {
        assert_eq!(
            html_token_merge("<p>same words</p>", "<p>same words</p>"),
            None
        );
    }

    #[test]
    fn a_fragment_too_long_to_compare_by_word() {
        let long = "lorem ipsum ".repeat(3000);

        assert_eq!(html_token_merge(&long, &format!("{long} tail")), None);
    }

    #[test]
    fn a_full_rewrite() {
        assert_eq!(
            html_token_merge("alpha beta gamma delta", "one two three four"),
            None
        );
    }

    #[test]
    fn an_edited_heading_that_changed_its_level() {
        assert_eq!(
            html_token_merge("<h2>one two three</h2>", "<h3>one two four</h3>"),
            None
        );
    }

    #[test]
    fn a_tag_that_never_closes() {
        assert_eq!(html_token_merge("<em>dangling", "plain text"), None);
    }

    #[test]
    fn a_closing_tag_with_no_opening_one() {
        assert_eq!(html_token_merge("ok", "a stray </strong> tag"), None);
    }
}

mod balance {
    use super::*;

    #[test]
    fn holds_for_nested_tags() {
        assert!(is_balanced(&format!("<strong>x</strong> {}", removed("y"))));
    }

    #[test]
    fn breaks_on_a_tag_that_never_closes() {
        assert!(!is_balanced("<strong>x"));
    }

    #[test]
    fn breaks_on_a_closing_tag_with_no_opening_one() {
        assert!(!is_balanced("x</em>"));
    }

    #[test]
    fn breaks_on_a_block_that_opens_inside_a_mark_and_closes_after_it() {
        assert!(!is_balanced(&format!("{}x</h2>", removed("<h2>"))));
    }

    #[test]
    fn holds_around_tags_that_never_close() {
        assert!(is_balanced(
            "<p>x<br />y<img src=\"a.png\"><!-- note --></p>"
        ));
    }
}

mod the_revision_in_an_image_address {
    use super::*;
    use crate::markdown::tests::fixtures::image;

    #[test]
    fn is_blanked_in_every_image() {
        let two = |rev: &str| format!("{} and {}", image(rev, "a.png"), image(rev, "b.png"));

        assert_eq!(
            strip_asset_rev(&two("head")),
            strip_asset_rev(&two("working-tree"))
        );
    }

    #[test]
    fn leaves_the_path_after_it() {
        let stripped = strip_asset_rev(&image("head", "a.png"));

        assert_has(&stripped, "path=a.png");
        assert_lacks(&stripped, "head");
    }

    #[test]
    fn is_not_looked_for_in_the_alt_text() {
        let image = format!("{} alt=\"rev=1\"", image("head", "a.png"));

        assert_has(&strip_asset_rev(&image), "rev=1");
    }

    #[test]
    fn is_not_looked_for_in_prose() {
        let prose = "say rev=head aloud, the prev=old flag, `--rev=main`";

        assert_eq!(strip_asset_rev(prose), prose);
    }
}
