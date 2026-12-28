use super::super::code::Code;
use super::super::mark::Mark;
use super::super::rendering::write_classed;
use crate::markup::{FOLD_NOTE_CLASS, Markup};
use crate::syntax::{self, ClassedText, SyntaxToken};
use crate::word_spans::WordSpan;
use std::fmt::Write;
use std::ops::Range;

#[derive(Clone)]
pub(super) struct CodeLine {
    html: String,
    tint: Option<Mark>,
    is_near_a_change: bool,
}

pub(super) struct CodeSide<'a> {
    pub(super) code: &'a Code,
    pub(super) words: &'a [Vec<WordSpan>],
    /// An empty one stands where the other side alone has lines.
    pub(super) changes: Vec<&'a Range<usize>>,
    pub(super) mark: Mark,
}

impl CodeSide<'_> {
    pub(super) fn lines(&self, context_lines: u32) -> Vec<CodeLine> {
        let mut highlighter = self
            .code
            .language
            .as_deref()
            .and_then(syntax::create_highlighter_by_token);
        let context = usize::try_from(context_lines).unwrap_or(usize::MAX);

        self.code
            .text
            .lines()
            .zip(self.words)
            .enumerate()
            .map(|(at, (line, words))| {
                let tokens = highlighter.as_mut().map_or_else(Vec::new, |highlighter| {
                    syntax::highlight_line_with(highlighter, line)
                });
                let distance = self.distance_to_a_change(at);

                CodeLine {
                    html: line_html(line, &tokens, words, self.mark),
                    tint: (distance == 0).then_some(self.mark),
                    is_near_a_change: distance <= context,
                }
            })
            .collect()
    }

    fn distance_to_a_change(&self, line: usize) -> usize {
        self.changes
            .iter()
            .map(|change| {
                if line < change.start {
                    change.start - line
                } else {
                    (line + 1).saturating_sub(change.end)
                }
            })
            .min()
            .unwrap_or(usize::MAX)
    }
}

fn line_html(line: &str, tokens: &[SyntaxToken], words: &[WordSpan], mark: Mark) -> String {
    let mut html = String::with_capacity(line.len() * 2);
    let (tag, class) = mark.word();
    let parts: Vec<ClassedText<'_>> = syntax::classed_text(line, tokens, words).collect();
    for run in parts.chunk_by(|one, next| one.emphasized == next.emphasized) {
        if run[0].emphasized {
            let _ = write!(html, "<{tag} class=\"{class}\">");
        }
        for part in run {
            write_classed(&mut html, part).expect("writing to a String cannot fail");
        }
        if run[0].emphasized {
            let _ = write!(html, "</{tag}>");
        }
    }

    html
}

pub(super) fn whole(lines: &[CodeLine]) -> Markup {
    let mut code = String::new();
    write_lines(&mut code, lines);

    code_block(&code)
}

/// `None` when every line is near a change, or none is.
pub(super) fn folded(lines: &[CodeLine]) -> Option<Markup> {
    let is_near = |line: &CodeLine| line.is_near_a_change;
    if lines.iter().all(is_near) || !lines.iter().any(is_near) {
        return None;
    }

    let mut code = String::new();
    for run in lines.chunk_by(|one, next| is_near(one) == is_near(next)) {
        if is_near(&run[0]) {
            write_lines(&mut code, run);
        } else {
            let plural = if run.len() == 1 { "" } else { "s" };
            let _ = write!(
                code,
                "<span class=\"{FOLD_NOTE_CLASS}\">{} line{plural} hidden\n</span>",
                run.len()
            );
        }
    }

    Some(code_block(&code))
}

/// A tinted line holds its own line break. As a block of its own, it would otherwise
/// leave the break after it as an empty line.
fn write_lines(code: &mut String, lines: &[CodeLine]) {
    for CodeLine { html, tint, .. } in lines {
        let _ = match tint {
            Some(mark) => write!(code, "<span class=\"{}\">{html}\n</span>", mark.tint()),
            None => writeln!(code, "{html}"),
        };
    }
}

fn code_block(code: &str) -> Markup {
    Markup::sanitized(&format!("<pre><code>{code}</code></pre>\n"))
}
