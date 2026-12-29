use crate::common::context::TestContext;

#[test]
fn each_line_is_coloured_past_its_gutter() {
    let context = TestContext::new_empty();
    let review = context.review();

    review.comment_quoting("src/main.rs", "+let x = 1;\n fn y() {}");

    let lines = review.threads().remove(0).excerpt_spans;
    let keyword = &lines[0][0];
    assert_eq!(lines.len(), 2);
    assert_eq!((keyword.start, keyword.end), (0, 3));
    assert_ne!(keyword.syntax_class, "");
    assert_eq!(lines[1].last().map(|span| span.end), Some(9));
}

#[test]
fn a_file_in_an_unknown_language_is_left_uncoloured() {
    let context = TestContext::new_empty();
    let review = context.review();

    review.comment_quoting("notes.unknownext", "+plain words");

    let lines = review.threads().remove(0).excerpt_spans;
    let classes: Vec<_> = lines[0].iter().map(|span| &span.syntax_class).collect();
    assert_eq!(classes, [""]);
}
