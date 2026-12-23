//! A document cut into its top-level blocks.

use super::legibility::shows_nothing;
use super::rendering::{apply_image_rewrite, build_image_rewrite, build_options, format_node};
use crate::markup::Markup;
use comrak::nodes::{AstNode, NodeValue};
use trunk_git::blob_reader::RevSpec;

/// A top-level block reduced to what the diff needs.
pub(super) struct Block {
    /// Its node kind. A paragraph never pairs with a heading.
    pub(super) kind: String,
    pub(super) html: Markup,
    /// The block's own markdown lines, which name it whatever revision rendered
    /// it. HTML cannot, since each side's revision is in its image URLs.
    pub(super) source: String,
    pub(super) content: Content,
    /// 1-based and inclusive, as the leaves' lines are.
    pub(super) start_line: u32,
    pub(super) end_line: u32,
}

pub(super) enum Content {
    /// A paragraph, a heading, anything with no rows or items to tell apart. The
    /// HTML is unsanitized, for the word merge to read.
    Whole {
        raw_html: String,
    },
    Leaves(Container),
}

/// A table or a list.
pub(super) struct Container {
    pub(super) leaves: Vec<Leaf>,
    /// The container's unsanitized HTML with each element's source position on it.
    pub(super) annotated_html: String,
}

/// One row of a table or item of a list.
pub(super) struct Leaf {
    /// Its kind and visible text, which the leaf diff compares, so a reflowed leaf
    /// matches its old self.
    pub(super) signature: String,
    /// Its `data-sourcepos`, which with its tag finds its element in the
    /// container's HTML.
    pub(super) sourcepos: String,
    /// The HTML tag it renders as: `li`, `tr`, or nothing for any other node.
    pub(super) tag: &'static str,
    /// Its own unsanitized HTML, for the word merge to read.
    pub(super) raw_html: String,
    pub(super) start_line: u32,
    pub(super) end_line: u32,
}

/// Parse a document and reduce each of its top-level blocks.
///
/// Front matter is already rewritten into a table in `markdown`, the text the
/// caller line-diffs, so blocks and lines share one numbering. Front matter that
/// would not rewrite is left out.
pub(super) fn extract_blocks(
    markdown: &str,
    asset_repo: &str,
    file_path: &str,
    rev: &RevSpec,
) -> Vec<Block> {
    let arena = comrak::Arena::new();
    let plain = build_options();
    let mut annotated = build_options();
    annotated.render.sourcepos = true;
    let root = comrak::parse_document(&arena, markdown, &plain);
    apply_image_rewrite(root, &build_image_rewrite(asset_repo, file_path, rev));
    let source = Source {
        lines: markdown.lines().collect(),
        plain,
        annotated,
    };

    root.children()
        .filter(|node| !matches!(node.data.borrow().value, NodeValue::FrontMatter(_)))
        .map(|node| source.block(node))
        .collect()
}

/// The document's lines and the two ways its nodes are rendered.
struct Source<'a> {
    lines: Vec<&'a str>,
    plain: comrak::Options<'static>,
    annotated: comrak::Options<'static>,
}

impl Source<'_> {
    fn block<'n>(&self, node: &'n AstNode<'n>) -> Block {
        let span = node.data.borrow().sourcepos;
        let last = span.end.line.min(self.lines.len());
        let source = self.lines[span.start.line - 1..last].join("\n");
        let raw_html = format_node(node, &self.plain);

        Block {
            kind: kind(node).to_owned(),
            html: shown(&raw_html, &source),
            source,
            content: leaf_parent(node).map_or_else(
                || Content::Whole { raw_html },
                |parent| {
                    Content::Leaves(Container {
                        leaves: parent.children().map(|child| self.leaf(child)).collect(),
                        annotated_html: format_node(node, &self.annotated),
                    })
                },
            ),
            start_line: line_number(span.start.line),
            end_line: line_number(span.end.line),
        }
    }

    fn leaf<'n>(&self, node: &'n AstNode<'n>) -> Leaf {
        let span = node.data.borrow().sourcepos;

        Leaf {
            signature: signature(node),
            sourcepos: span.to_string(),
            tag: leaf_tag(node),
            raw_html: without_table_section(&format_node(node, &self.plain)).to_owned(),
            start_line: line_number(span.start.line),
            end_line: line_number(span.end.line),
        }
    }
}

fn line_number(line: usize) -> u32 {
    u32::try_from(line).unwrap_or(u32::MAX)
}

fn kind<'n>(node: &'n AstNode<'n>) -> &'static str {
    node.data.borrow().value.xml_node_name()
}

/// What the block puts on screen. Raw HTML sanitizes away to nothing, so a
/// `<details>` section shows its source instead of reaching the reader blank. The
/// source is judged by its own characters, since an element's name is the very
/// content to show.
fn shown(raw_html: &str, source: &str) -> Markup {
    let rendered = Markup::sanitized(raw_html);
    if shows_nothing(&rendered) && !source.trim().is_empty() {
        return Markup::sanitized(&as_code(source));
    }

    rendered
}

/// The source in the element fenced code uses, with no language class, since the
/// block's language is unknown.
fn as_code(source: &str) -> String {
    let mut escaped = String::new();
    comrak::html::escape(&mut escaped, source).expect("escaping to a String cannot fail");

    format!("<pre><code>{escaped}</code></pre>\n")
}

/// A row's own render carries the section tag it would open or close in its table:
/// `<thead>…</thead>` around a header row, an unclosed `<tbody>` before the first
/// body row. The leaf is the `<tr>` alone.
fn without_table_section(html: &str) -> &str {
    let mut row = html.trim();
    for opening in ["<thead>", "<tbody>"] {
        row = row.strip_prefix(opening).unwrap_or(row).trim_start();
    }
    for closing in ["</thead>", "</tbody>"] {
        row = row.strip_suffix(closing).unwrap_or(row).trim_end();
    }

    row
}

/// A leaf's kind and its whitespace-collapsed text.
fn signature<'n>(node: &'n AstNode<'n>) -> String {
    let mut text = String::new();
    for inner in node.descendants() {
        let data = inner.data.borrow();
        let own: &str = match &data.value {
            NodeValue::Text(literal) => literal,
            NodeValue::HtmlInline(literal) => literal,
            NodeValue::Code(code) => &code.literal,
            NodeValue::CodeBlock(code) => &code.literal,
            NodeValue::HtmlBlock(html) => &html.literal,
            _ => continue,
        };
        text.push_str(own);
        text.push(' ');
    }
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");

    format!("{}:{words}", kind(node))
}

fn leaf_tag<'n>(node: &'n AstNode<'n>) -> &'static str {
    match kind(node) {
        // A task-list item is its own node but renders as an ordinary <li>.
        "item" | "taskitem" => "li",
        "table_row" => "tr",
        _ => "",
    }
}

/// The node whose children are a block's leaves, or `None` when the block has
/// none.
///
/// A quote holding one list or table and nothing else lends its leaves from it, so
/// a quoted list marks and folds as the same list unquoted does. A quote around
/// prose is read as one fragment.
fn leaf_parent<'n>(node: &'n AstNode<'n>) -> Option<&'n AstNode<'n>> {
    let has_leaves = |node: &'n AstNode<'n>| matches!(kind(node), "table" | "list");
    if has_leaves(node) {
        return Some(node);
    }

    if kind(node) != "block_quote" {
        return None;
    }

    let mut children = node.children();
    let only = children.next().filter(|_| children.next().is_none())?;

    has_leaves(only).then_some(only)
}
