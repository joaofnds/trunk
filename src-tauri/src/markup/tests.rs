mod rendered_document;
mod sanitizing_cases;

use super::*;
use rendered_document::trunk_rendered;
use sanitizing_cases::{draws_a_checkbox, trunk_renders};

trunk_renders! {
    trunk_renders_a_syntax_class => "syn-keyword";
    trunk_renders_a_regular_expression => "syn-regexp";
    trunk_renders_an_escape => "syn-escape";
    trunk_renders_an_added_word => "md-word-add";
    trunk_renders_a_deleted_word => "md-word-delete";
    trunk_renders_an_added_leaf => "md-added";
    trunk_renders_a_removed_leaf => "md-removed";
    trunk_renders_a_fold_note => FOLD_NOTE_CLASS;
    trunk_renders_a_checkbox => r#"type=\"checkbox\""#;
    trunk_renders_a_repository_image => "trunk-asset:";
}

#[test]
fn markup_trunk_rendered_comes_through_a_second_sanitization_unchanged() {
    let rendered = trunk_rendered();

    let sanitized = sanitized_within(rendered.clone());

    assert_eq!(sanitized, Some(rendered));
}

#[test]
fn a_fold_note_keeps_its_span_across_a_table() {
    let note = format!(
        r#"<table><tbody><tr class="{FOLD_NOTE_CLASS}"><td colspan="3">2 rows hidden</td></tr></tbody></table>"#
    );

    let sanitized = Markup::sanitized(&note);

    assert_eq!(&*sanitized, note);
}

draws_a_checkbox! {
    a_password_field_is_drawn_as_a_checkbox => r#"<input type="password">"#;
    a_text_field_is_drawn_as_a_checkbox => r#"<input type="text">"#;
    a_submit_button_is_drawn_as_a_checkbox => r#"<input type="submit">"#;
    a_file_picker_is_drawn_as_a_checkbox => r#"<input type="file">"#;
    an_input_of_no_type_is_drawn_as_a_checkbox => "<input>";
    a_checkbox_stays_a_checkbox => r#"<input type="checkbox">"#;
}
