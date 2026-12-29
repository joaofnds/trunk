use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;

use comrak::adapters::SyntaxHighlighterAdapter;

use super::code::Code;
use crate::markup::Markup;
use crate::syntax::{self, ClassedText};

struct TrunkSyntaxAdapter;

impl SyntaxHighlighterAdapter for TrunkSyntaxAdapter {
    fn write_highlighted(
        &self,
        output: &mut dyn FmtWrite,
        lang: Option<&str>,
        code: &str,
    ) -> std::fmt::Result {
        write_code(output, lang, code)
    }

    fn write_pre_tag(
        &self,
        output: &mut dyn FmtWrite,
        attributes: HashMap<&'static str, Cow<'_, str>>,
    ) -> std::fmt::Result {
        comrak::html::write_opening_tag(output, "pre", attributes)
    }

    fn write_code_tag(
        &self,
        output: &mut dyn FmtWrite,
        attributes: HashMap<&'static str, Cow<'_, str>>,
    ) -> std::fmt::Result {
        comrak::html::write_opening_tag(output, "code", attributes)
    }
}

fn write_code(output: &mut dyn FmtWrite, lang: Option<&str>, code: &str) -> std::fmt::Result {
    match lang.and_then(syntax::create_highlighter_by_token) {
        Some(mut hl) => write_highlighted_lines(output, &mut hl, code),
        None => comrak::html::escape(output, code),
    }
}

fn write_highlighted_lines(
    output: &mut dyn FmtWrite,
    hl: &mut syntect::easy::HighlightLines<'_>,
    code: &str,
) -> std::fmt::Result {
    let mut lines = code.split('\n').peekable();
    while let Some(line) = lines.next() {
        let tokens = syntax::highlight_line_with(hl, line);
        for part in syntax::classed_text(line, &tokens, &[]) {
            write_classed(output, &part)?;
        }
        if lines.peek().is_some() {
            output.write_str("\n")?;
        }
    }

    Ok(())
}

pub(super) fn write_classed(output: &mut dyn FmtWrite, part: &ClassedText<'_>) -> std::fmt::Result {
    if part.class.is_empty() {
        return comrak::html::escape(output, part.text);
    }

    write!(output, "<span class=\"{}\">", part.class)?;
    comrak::html::escape(output, part.text)?;

    output.write_str("</span>")
}

pub(super) fn render_html(markdown: &str, options: &comrak::Options<'_>) -> Markup {
    let arena = comrak::Arena::new();
    let root = comrak::parse_document(&arena, markdown, options);

    Markup::sanitized(&format_node(root, options))
}

pub(super) fn render_code(code: &Code) -> Markup {
    let mut html = String::from("<pre><code>");
    write_code(&mut html, code.language.as_deref(), &code.text)
        .expect("writing to a String cannot fail");
    html.push_str("</code></pre>\n");

    Markup::sanitized(&html)
}

/// Shared by the whole-document renderer and the per-block diff, so both parse
/// identically.
///
/// Without the front matter delimiter, `---` reads as a thematic break and the YAML leaks
/// as a paragraph. `render.unsafe` stays off, with ammonia as the authoritative second
/// layer.
pub(super) fn build_options() -> comrak::Options<'static> {
    let mut options = comrak::Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    options.extension.autolink = true;
    options.extension.front_matter_delimiter = Some("---".to_string());
    options.render.r#unsafe = false;

    options
}

/// Given a top-level block node rather than the document root, comrak emits only that
/// block's fragment. The HTML is unsanitized.
pub(super) fn format_node<'a>(
    node: &'a comrak::nodes::AstNode<'a>,
    options: &comrak::Options<'_>,
) -> String {
    let adapter = TrunkSyntaxAdapter;
    let mut plugins = comrak::options::Plugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&adapter);
    let mut html = String::new();
    comrak::format_html_with_plugins(node, options, &mut html, &plugins)
        .expect("formatting to a String cannot fail");

    html
}
