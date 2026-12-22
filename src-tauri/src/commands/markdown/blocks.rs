use comrak::nodes::NodeValue;
use trunk_git::blob_reader::RevSpec;

use super::block_diff::source_fallback;
use super::fragments::strip_table_section;
use super::legibility::shows_nothing;
use super::rendering::{apply_image_rewrite, build_image_rewrite, build_options, format_node};
use crate::markup::Markup;

/// A top-level block reduced to what the diff needs: its node kind (the pairing
/// gate — a paragraph never merges with a heading), its rendered, sanitized HTML
/// fragment, and its 1-based inclusive sourcepos line span (how the line diff's
/// dirty lines map onto blocks). Multi-leaf containers (table, list) also carry
/// their leaf rows/items and a sourcepos-annotated fragment, so a container
/// classified `Changed` can tint just the changed `<tr>`/`<li>` inside.
pub(super) struct Block {
    pub(super) kind: String,
    pub(super) html: Markup,
    /// Raw (pre-sanitize) comrak HTML for the word-level merge. Populated only for
    /// single-leaf blocks (paragraph, heading); empty for containers, which merge
    /// via their `sourcepos_html` leaf-tint path instead. Never serialized.
    pub(super) raw_html: String,
    /// The block's raw markdown lines — its rev-INDEPENDENT identity. Anchor
    /// matching compares this, never `html`: rendered html embeds each side's
    /// rev in image URLs, so identical markdown renders differently per side.
    pub(super) source: String,
    pub(super) leaves: Vec<Leaf>,
    pub(super) sourcepos_html: String,
    pub(super) start_line: u32,
    pub(super) end_line: u32,
}

/// A direct-child leaf of a container (a table row or list item): its signature
/// for the inner diff, its `data-sourcepos` value, which uniquely identifies its
/// element in the sourcepos-annotated fragment so a tint or a word-marked
/// replacement lands on the right row, and its raw (pre-sanitize) HTML, the
/// word merge's input.
pub(super) struct Leaf {
    pub(super) signature: String,
    pub(super) sourcepos: String,
    pub(super) raw_html: String,
    /// The HTML tag this leaf renders as (`li`, `tr`). A one-item list gives the
    /// `<ul>` and its only `<li>` the SAME `data-sourcepos`, so a lookup keyed on
    /// sourcepos alone finds the container and tints or splices that instead of
    /// the item. Both lookups match tag and sourcepos together.
    pub(super) tag: String,
    /// 1-based inclusive source-line span, read off the same comrak
    /// `Sourcepos` that `sourcepos` stringifies. The fold budgets context by
    /// line distance to a changed line, not by how many leaves away a leaf
    /// sits.
    pub(super) start_line: u32,
    pub(super) end_line: u32,
}

/// The signature for a container's leaf (a table row or list item): its node
/// type plus its whitespace-collapsed text. The leaf-tint inner diff aligns
/// leaves by these, so a reflowed-but-equal leaf stays untinted.
fn block_signature<'a>(node: &'a comrak::nodes::AstNode<'a>) -> String {
    let mut text = String::new();
    for d in node.descendants() {
        match &d.data.borrow().value {
            NodeValue::Text(t) => {
                text.push_str(t);
                text.push(' ');
            }
            NodeValue::HtmlInline(t) => {
                text.push_str(t);
                text.push(' ');
            }
            NodeValue::Code(c) => {
                text.push_str(&c.literal);
                text.push(' ');
            }
            NodeValue::CodeBlock(c) => {
                text.push_str(&c.literal);
                text.push(' ');
            }
            NodeValue::HtmlBlock(h) => {
                text.push_str(&h.literal);
                text.push(' ');
            }
            _ => {}
        }
    }
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let kind = node.data.borrow().value.xml_node_name();
    format!("{kind}:{normalized}")
}

/// The HTML tag a container's leaf renders as. Empty for anything else, which
/// makes both sourcepos lookups decline rather than guess at the element.
fn leaf_tag(node: &comrak::nodes::AstNode<'_>) -> &'static str {
    match node.data.borrow().value.xml_node_name() {
        // A task-list item is its own comrak node but renders as an ordinary
        // <li>. Omitting it made both lookups decline, so every mark on a task
        // list vanished and the fold stopped folding.
        "item" | "taskitem" => "li",
        "table_row" => "tr",
        _ => "",
    }
}

/// The node whose children are a block's leaves, or `None` when the block has
/// none and takes the whole-fragment path instead.
///
/// A table's and a list's own children are its rows and items. A blockquote's
/// are whatever it wraps, so a quote holding one list or table lends its leaves
/// from that: without this a quoted twenty-item list had no leaves, so nothing
/// to tint and nothing to fold, and it rendered whole while the identical
/// unquoted list folded to three items.
///
/// A quote wrapping prose, or several blocks, keeps the single-leaf path: its
/// children are paragraphs, and the word merge already reads the whole quote as
/// one fragment.
fn leaf_parent<'a>(node: &'a comrak::nodes::AstNode<'a>) -> Option<&'a comrak::nodes::AstNode<'a>> {
    fn is_container(node: &comrak::nodes::AstNode<'_>) -> bool {
        let kind = node.data.borrow().value.xml_node_name();
        kind == "table" || kind == "list"
    }

    if is_container(node) {
        return Some(node);
    }
    if node.data.borrow().value.xml_node_name() != "block_quote" {
        return None;
    }
    let mut children = node.children();
    let only = children.next().filter(|_| children.next().is_none())?;
    is_container(only).then_some(only)
}

/// Parse a document and reduce each top-level block (direct child of the comrak
/// root) to a `Block`. `markdown` must already be front-matter-rewritten
/// (`front_matter_as_table`) — the caller line-diffs that same text, keeping the
/// block spans and the diff in one coordinate system; a rewrite that failed
/// leaves raw front matter, which comrak parses and this filter suppresses.
/// Images are rewritten once over the whole tree first, so each fragment
/// resolves them like the whole-doc render would.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub(super) fn extract_blocks(
    markdown: &str,
    asset_repo: &str,
    file_path: &str,
    rev: &RevSpec,
) -> Vec<Block> {
    let arena = comrak::Arena::new();
    let options = build_options();
    let mut options_sp = build_options();
    options_sp.render.sourcepos = true;
    let root = comrak::parse_document(&arena, markdown, &options);
    apply_image_rewrite(root, &build_image_rewrite(asset_repo, file_path, rev));
    let lines: Vec<&str> = markdown.lines().collect();
    root.children()
        .filter(|n| !matches!(n.data.borrow().value, NodeValue::FrontMatter(_)))
        .map(|n| {
            let kind = n.data.borrow().value.xml_node_name();
            let raw = format_node(n, &options);
            let (leaves, sourcepos_html, raw_html) = leaf_parent(n).map_or_else(
                || (Vec::new(), String::new(), raw.clone()),
                |container| {
                    let leaves = container
                        .children()
                        .map(|c| {
                            let sp = c.data.borrow().sourcepos;
                            Leaf {
                                signature: block_signature(c),
                                sourcepos: sp.to_string(),
                                raw_html: strip_table_section(&format_node(c, &options))
                                    .to_string(),
                                tag: leaf_tag(c).to_string(),
                                start_line: u32::try_from(sp.start.line).unwrap_or(u32::MAX),
                                end_line: u32::try_from(sp.end.line).unwrap_or(u32::MAX),
                            }
                        })
                        .collect();
                    (leaves, format_node(n, &options_sp), String::new())
                },
            );
            let sourcepos = n.data.borrow().sourcepos;
            let (start_line, end_line) = (sourcepos.start.line, sourcepos.end.line);
            // Raw HTML sanitizes away to nothing; such a block shows its
            // source rather than reaching the reader blank. Decided
            // here, once, so every row kind — changed, added, removed and the
            // unchanged context between them — inherits it.
            let sanitized = Markup::sanitized(&raw);
            let source = lines[start_line - 1..end_line.min(lines.len())].join("\n");
            // `visible` is the wrong test for the source: it strips anything
            // between angle brackets, so `<keep>` reads as empty text when it
            // is the very content to show. The source is judged by its own
            // characters instead.
            let html = if shows_nothing(&sanitized) && !source.trim().is_empty() {
                Markup::sanitized(&source_fallback(&source))
            } else {
                sanitized
            };
            Block {
                kind: kind.to_string(),
                html,
                raw_html,
                source,
                leaves,
                sourcepos_html,
                start_line: u32::try_from(start_line).unwrap_or(u32::MAX),
                end_line: u32::try_from(end_line).unwrap_or(u32::MAX),
            }
        })
        .collect()
}
