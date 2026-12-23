use super::fixtures::assert_has;
use crate::commands::markdown::render_comment_text;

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
