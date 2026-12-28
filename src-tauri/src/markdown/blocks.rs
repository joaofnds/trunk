use super::code::Code;
use super::document::Document;
use super::legibility::shows_nothing;
use super::rendering::{build_options, format_node};
use crate::markup::Markup;
use comrak::nodes::{AstNode, ListType, NodeValue};

pub(super) struct Block {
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
    /// The HTML is unsanitized, for the word merge to read.
    Whole {
        raw_html: String,
    },
    Leaves(Container),
    Code(Code),
}

pub(super) struct Container {
    pub(super) leaves: Vec<Leaf>,
    /// Unsanitized, with each element's source position on it.
    pub(super) annotated_html: String,
}

pub(super) struct Leaf {
    /// The kind and the visible text, so a reflowed leaf matches its old self in the leaf
    /// diff.
    pub(super) signature: String,
    pub(super) sourcepos: String,
    /// `li`, `tr`, or nothing for any other node.
    pub(super) tag: &'static str,
    /// The number an item of an ordered list shows.
    pub(super) number: Option<usize>,
    pub(super) is_table_header: bool,
    /// Unsanitized, for the word merge to read.
    pub(super) raw_html: String,
    pub(super) start_line: u32,
    pub(super) end_line: u32,
}

/// Front matter is already rewritten into a table in `markdown`, the text the caller
/// line-diffs, so blocks and lines share one numbering. Front matter that would not
/// rewrite is left out.
pub(super) fn extract_blocks(markdown: &str, document: Document<'_>) -> Vec<Block> {
    let arena = comrak::Arena::new();
    let plain = build_options();
    let mut annotated = build_options();
    annotated.render.sourcepos = true;
    let root = comrak::parse_document(&arena, markdown, &plain);
    document.address_images(root);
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

struct Source<'a> {
    lines: Vec<&'a str>,
    plain: comrak::Options<'static>,
    annotated: comrak::Options<'static>,
}

impl Source<'_> {
    /// Raw HTML sanitizes away to nothing, so a `<details>` section shows its source
    /// instead of reaching the reader blank. The source is judged by its own characters,
    /// since an element's name is the very content to show.
    fn block<'n>(&self, node: &'n AstNode<'n>) -> Block {
        let span = node.data.borrow().sourcepos;
        let last = span.end.line.min(self.lines.len());
        let source = self.lines[span.start.line - 1..last].join("\n");
        let raw_html = format_node(node, &self.plain);
        let rendered = Markup::sanitized(&raw_html);
        let (html, content) = if shows_nothing(&rendered) && !source.trim().is_empty() {
            let code = Code {
                language: None,
                text: format!("{source}\n"),
            };
            (Markup::sanitized(&as_code(&source)), Content::Code(code))
        } else {
            (rendered, self.content(node, raw_html))
        };

        Block {
            kind: kind(node).to_owned(),
            html,
            source,
            content,
            start_line: line_number(span.start.line),
            end_line: line_number(span.end.line),
        }
    }

    fn content<'n>(&self, node: &'n AstNode<'n>, raw_html: String) -> Content {
        if let NodeValue::CodeBlock(code) = &node.data.borrow().value {
            return Content::Code(Code {
                language: code.info.split_whitespace().next().map(str::to_owned),
                text: code.literal.clone(),
            });
        }

        let Some(parent) = leaf_parent(node) else {
            return Content::Whole { raw_html };
        };

        let first = first_number(parent);

        Content::Leaves(Container {
            leaves: parent
                .children()
                .enumerate()
                .map(|(index, child)| Leaf {
                    number: first.map(|first| first + index),
                    ..self.leaf(child)
                })
                .collect(),
            annotated_html: format_node(node, &self.annotated),
        })
    }

    fn leaf<'n>(&self, node: &'n AstNode<'n>) -> Leaf {
        let span = node.data.borrow().sourcepos;

        Leaf {
            signature: signature(node),
            sourcepos: span.to_string(),
            tag: leaf_tag(node),
            number: None,
            is_table_header: matches!(node.data.borrow().value, NodeValue::TableRow(true)),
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

fn first_number<'n>(node: &'n AstNode<'n>) -> Option<usize> {
    match node.data.borrow().value {
        NodeValue::List(list) if list.list_type == ListType::Ordered => Some(list.start),
        _ => None,
    }
}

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
