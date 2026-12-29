use super::fixtures::assert_has;
use crate::markdown::{comment_on_one_line, render_comment_text};

#[test]
fn a_comment_keeps_each_line_it_was_written_on() {
    let html = render_comment_text("Agreed, but\nsee the second point.");

    assert_has(&html, "Agreed, but<br>");
}

#[test]
fn a_comment_opening_with_a_rule_keeps_the_text_under_it() {
    let html = render_comment_text("---\nnot front matter\n---\n\nbody");

    assert_has(&html, "not front matter");
}

#[test]
fn a_comment_crosses_to_the_window_as_markup() {
    let rendered = serde_json::to_value(render_comment_text("hi")).unwrap();

    assert_eq!(rendered, serde_json::json!({ "markup": "<p>hi</p>\n" }));
}

mod on_one_line {
    use super::comment_on_one_line;

    #[test]
    fn says_the_words_without_their_marks() {
        let line = comment_on_one_line("Keep `price` until the **importer** _moves_");

        assert_eq!(line, "Keep price until the importer moves");
    }

    #[test]
    fn says_a_link_by_its_text() {
        let line = comment_on_one_line("See [the plan](https://example.com/plan).");

        assert_eq!(line, "See the plan.");
    }

    #[test]
    fn says_each_line_and_block_after_the_one_before() {
        let line = comment_on_one_line("In\norder:\n\n- importer\n- page");

        assert_eq!(line, "In order: importer page");
    }

    #[test]
    fn says_the_words_around_a_block_of_code() {
        let line = comment_on_one_line("Before\n```ts\nsave(price);\n```\nafter");

        assert_eq!(line, "Before after");
    }

    #[test]
    fn says_the_code_when_there_is_nothing_else() {
        let line = comment_on_one_line("```ts\nconst price = 1;\nsave(price);\n```");

        assert_eq!(line, "const price = 1; save(price);");
    }
}
