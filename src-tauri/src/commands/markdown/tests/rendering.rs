use super::fixtures::{assert_has, assert_lacks, diff_rows};
use crate::commands::markdown::rendering::{build_options, format_node, render_html};
use crate::syntax;

/// `markdown` as Trunk renders a whole file.
fn render(markdown: &str) -> String {
    render_html(markdown, &build_options()).to_string()
}

#[test]
fn headings_and_emphasis_render() {
    let html = render("# Title\n\nsome **bold** text");

    assert_eq!(
        html,
        "<h1>Title</h1>\n<p>some <strong>bold</strong> text</p>\n"
    );
}

#[test]
fn a_block_is_formatted_without_the_rest_of_its_document() {
    let arena = comrak::Arena::new();
    let options = build_options();
    let document = comrak::parse_document(&arena, "# Title\n\nbody paragraph", &options);

    let html = format_node(document.first_child().unwrap(), &options);

    assert_eq!(html, "<h1>Title</h1>\n");
}

#[test]
fn a_task_list_keeps_its_checkboxes() {
    let html = render("- [x] done\n- [ ] todo");

    assert_eq!(html.matches(r#"type="checkbox""#).count(), 2, "{html}");
}

#[test]
fn front_matter_stays_out_of_the_page() {
    let html = render("---\nname: grill\nmetadata:\n  trigger: x\n---\n\n# Grill\n\nBody text.");

    assert_eq!(html, "<h1>Grill</h1>\n<p>Body text.</p>\n");
}

mod sanitizing {
    use super::*;

    #[test]
    fn a_script_is_stripped() {
        let html = render("hi\n\n<script>alert(1)</script>");

        assert_lacks(&html, "<script");
    }

    #[test]
    fn a_link_that_runs_code_loses_its_target() {
        let html = render("[click](javascript:alert(1))");

        assert_lacks(&html, "javascript:");
    }

    #[test]
    fn a_script_in_a_diff_is_stripped() {
        let rows = diff_rows("clean paragraph", "<script>alert(1)</script>\n\ntext");

        assert_lacks(&format!("{rows:?}"), "<script");
    }

    #[test]
    fn text_that_names_a_tint_never_becomes_one() {
        let rows = diff_rows("clean paragraph", "text md-added here");

        assert_lacks(&format!("{rows:?}"), r#"class=\"md-added"#);
    }
}

mod code_fences {
    use super::*;

    #[test]
    fn a_fence_is_colored_as_the_source_diff_colors_it() {
        let mut highlighter = syntax::Extension::of("main.rs")
            .highlighter()
            .expect("Rust has a grammar");
        let in_the_source_diff = syntax::highlight_line_with(&mut highlighter, "fn main() {}");

        let html = render("```rust\nfn main() {}\n```");

        let keyword = &in_the_source_diff[0];
        assert_has(
            &html,
            &format!(r#"<span class="{}">fn</span>"#, keyword.scope),
        );
    }

    #[test]
    fn an_object_key_keeps_its_color_after_sanitizing() {
        let html = render("```typescript\nconst x = { fontSize: 15 };\n```");

        assert_has(&html, r#"<span class="syn-property">fontSize</span>"#);
    }

    #[test]
    fn a_fence_in_an_unknown_language_renders_plain() {
        let html = render("```notalang999\na < b && c\n```");

        assert_has(&html, "a &lt; b");
        assert_lacks(&html, "syn-");
    }
}
