use trunk_git::blob_reader::RevSpec;

use super::*;
use crate::commands::markdown::{MarkdownDiffRequest, diff_markdown_blocks};

/// A Markdown change whose rendering carries every class, tag and scheme the
/// policy adds to ammonia's own.
fn trunk_rendered() -> Value {
    let document = |word: &str, step: &str, cell: &str, call: &str| {
        let list = (0..20)
            .map(|i| {
                if i == 9 {
                    format!("- item {step}")
                } else {
                    format!("- item {i}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        format!(
            "Some {word} here.\n\n- [x] done\n- [ ] {step}\n\n```rust\nfn main() {{ {call}(); }}\n```\n\n![logo](logo.png)\n\n| a | b |\n|---|---|\n| 1 | {cell} |\n\n{list}\n"
        )
    };
    let diff = diff_markdown_blocks(
        &document("text", "nine", "2", "run"),
        &document("words", "NINE", "3", "walk"),
        &MarkdownDiffRequest {
            repo_path: "/r".into(),
            asset_repo: "/r".into(),
            file_path: "d.md".into(),
            old_path: None,
            before_rev: RevSpec::Head,
            after_rev: RevSpec::WorkingTree,
            ignore_whitespace: false,
            context_lines: 1,
        },
    );

    serde_json::to_value(diff).unwrap()
}

macro_rules! trunk_renders {
        ($($name:ident => $feature:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let rendered = trunk_rendered().to_string();

                    assert!(rendered.contains($feature), "{rendered}");
                }
            )*
        };
    }

trunk_renders! {
    trunk_renders_a_syntax_class => "syn-keyword";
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

macro_rules! draws_a_checkbox {
        ($($name:ident => $html:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let sanitized = Markup::sanitized($html);

                    assert_eq!(&*sanitized, r#"<input type="checkbox">"#);
                }
            )*
        };
    }

draws_a_checkbox! {
    a_password_field_is_drawn_as_a_checkbox => r#"<input type="password">"#;
    a_text_field_is_drawn_as_a_checkbox => r#"<input type="text">"#;
    a_submit_button_is_drawn_as_a_checkbox => r#"<input type="submit">"#;
    a_file_picker_is_drawn_as_a_checkbox => r#"<input type="file">"#;
    an_input_of_no_type_is_drawn_as_a_checkbox => "<input>";
    a_checkbox_stays_a_checkbox => r#"<input type="checkbox">"#;
}
