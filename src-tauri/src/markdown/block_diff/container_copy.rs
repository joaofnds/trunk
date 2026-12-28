//! The changes are collected first and written in one pass, so a large table costs its
//! own length however many of its rows changed, and no change can move or rewrite the
//! element another one is looking for.

use super::super::blocks::{Container, Leaf};
use crate::markup::FOLD_NOTE_CLASS;
use std::fmt::Write;
use std::ops::Range;

pub(super) struct ContainerCopy<'a> {
    html: &'a str,
    leaves: Vec<LeafCopy<'a>>,
    removed_at_the_end: Vec<&'a Leaf>,
}

struct LeafCopy<'a> {
    leaf: &'a Leaf,
    element: Option<Range<usize>>,
    shown: Shown,
    removed_before: Vec<&'a Leaf>,
}

enum Shown {
    AsItIs,
    Tinted(Tint),
    Marked(String),
}

#[derive(Clone, Copy)]
pub(super) enum Tint {
    Added,
    Removed,
}

impl Tint {
    const fn class(self) -> &'static str {
        match self {
            Self::Added => "md-added",
            Self::Removed => "md-removed",
        }
    }
}

impl<'a> ContainerCopy<'a> {
    pub(super) fn of(container: &'a Container) -> Self {
        let html = container.annotated_html.as_str();
        let mut from = 0;
        let leaves = container
            .leaves
            .iter()
            .map(|leaf| {
                let element = element_of(html, leaf, from);
                from = element.as_ref().map_or(from, |element| element.end);

                LeafCopy {
                    leaf,
                    element,
                    shown: Shown::AsItIs,
                    removed_before: Vec::new(),
                }
            })
            .collect();

        Self {
            html,
            leaves,
            removed_at_the_end: Vec::new(),
        }
    }

    pub(super) fn tint(&mut self, leaf: usize, tint: Tint) {
        self.leaves[leaf].shown = Shown::Tinted(tint);
    }

    /// A header row renders on its own inside a `<thead>`, which would nest in the
    /// container's.
    pub(super) fn can_mark(&self, leaf: usize, marked: &str) -> bool {
        let copy = &self.leaves[leaf];

        copy.element.is_some()
            && marked
                .trim_start()
                .starts_with(&format!("<{}", copy.leaf.tag))
    }

    pub(super) fn mark(&mut self, leaf: usize, marked: String) {
        self.leaves[leaf].shown = Shown::Marked(marked);
    }

    /// A quote can hold a list on one side and a table on the other, and neither takes a
    /// leaf of the other.
    pub(super) fn insert_removed(&mut self, removed: &'a Leaf, at: usize) -> Option<()> {
        self.leaves
            .get(at)
            .or_else(|| self.leaves.last())
            .filter(|beside| beside.element.is_some() && beside.leaf.tag == removed.tag)?;

        match self.leaves.get_mut(at) {
            Some(copy) => copy.removed_before.push(removed),
            None => self.removed_at_the_end.push(removed),
        }

        Some(())
    }

    pub(super) fn whole(&self) -> String {
        self.write(&vec![Folded::Shown; self.leaves.len()])
    }

    pub(super) fn folded(&self, keep: &[bool]) -> Option<String> {
        let mut folded = Vec::with_capacity(keep.len());
        for run in keep.chunk_by(|one, next| one == next) {
            let leaves = &self.leaves[folded.len()..][..run.len()];
            let hides = |copy: &LeafCopy<'_>| !run[0] && copy.element.is_some();
            let hidden = leaves.iter().filter(|copy| hides(copy)).count();
            let mut note = Some(Folded::Note(hidden));
            folded.extend(leaves.iter().map(|copy| {
                if hides(copy) {
                    note.take().unwrap_or(Folded::Hidden)
                } else {
                    Folded::Shown
                }
            }));
        }

        folded
            .iter()
            .any(|folded| matches!(folded, Folded::Note(_)))
            .then(|| self.write(&folded))
    }

    fn write(&self, folded: &[Folded]) -> String {
        let mut out = String::with_capacity(self.html.len() * 2);
        let mut copied = 0;
        for (copy, folded) in self.leaves.iter().zip(folded) {
            let Some(element) = &copy.element else {
                continue;
            };

            out.push_str(&self.html[copied..element.start]);
            write_removed(&mut out, &copy.removed_before);
            match *folded {
                Folded::Shown => copy.write(&mut out, &self.html[element.clone()]),
                Folded::Hidden => {}
                Folded::Note(hidden) => write_note(&mut out, copy.leaf, hidden),
            }
            copied = element.end;
        }

        if !self.removed_at_the_end.is_empty() {
            let end = past_section_boundary(self.html, copied);
            out.push_str(&self.html[copied..end]);
            write_removed(&mut out, &self.removed_at_the_end);
            copied = end;
        }
        out.push_str(&self.html[copied..]);

        out
    }
}

#[derive(Clone, Copy)]
enum Folded {
    Shown,
    Hidden,
    Note(usize),
}

impl LeafCopy<'_> {
    fn write(&self, out: &mut String, element: &str) {
        match &self.shown {
            Shown::AsItIs => write_element(out, self.leaf, None, element),
            Shown::Marked(marked) => write_element(out, self.leaf, None, marked.trim_start()),
            Shown::Tinted(tint) => write_element(out, self.leaf, Some(*tint), element),
        }
    }
}

/// The attributes go on the element the leaf's own tag opens. The container can share the
/// leaf's source position, and the sanitizer keeps a tint on a leaf alone.
///
/// An item states its number, since the browser would count a removed item and a fold's
/// note above it.
fn write_element(out: &mut String, leaf: &Leaf, tint: Option<Tint>, element: &str) {
    let (open, rest) = element.split_at(1 + leaf.tag.len());
    out.push_str(open);
    if let Some(tint) = tint {
        let _ = write!(out, " class=\"{}\"", tint.class());
    }
    if let Some(number) = leaf.number {
        let _ = write!(out, " value=\"{number}\"");
    }
    out.push_str(rest);
}

fn write_removed(out: &mut String, removed: &[&Leaf]) {
    if removed.is_empty() {
        return;
    }

    for leaf in removed {
        out.push('\n');
        write_element(out, leaf, Some(Tint::Removed), leaf.raw_html.trim());
    }
    out.push('\n');
}

fn write_note(out: &mut String, leaf: &Leaf, hidden: usize) {
    let plural = if hidden == 1 { "" } else { "s" };
    let _ = if leaf.tag == "tr" {
        let columns = leaf
            .raw_html
            .matches("<td")
            .count()
            .max(leaf.raw_html.matches("<th").count())
            .max(1);
        write!(
            out,
            "<tr class=\"{FOLD_NOTE_CLASS}\"><td colspan=\"{columns}\">{hidden} row{plural} hidden</td></tr>"
        )
    } else {
        write!(
            out,
            "<li class=\"{FOLD_NOTE_CLASS}\">{hidden} item{plural} hidden</li>"
        )
    };
}

/// The tag and the source position have to match together, because a one-item list gives
/// the `<ul>` and its only `<li>` the same position.
fn element_of(html: &str, leaf: &Leaf, from: usize) -> Option<Range<usize>> {
    if leaf.tag.is_empty() {
        return None;
    }

    let opening = format!("<{} data-sourcepos=\"{}\"", leaf.tag, leaf.sourcepos);
    let start = from + html[from..].find(&opening)?;

    Some(start..start + element_length(&html[start..], leaf)?)
}

fn element_length(html: &str, leaf: &Leaf) -> Option<usize> {
    let (open, close) = (format!("<{}", leaf.tag), format!("</{}>", leaf.tag));
    let mut depth = 0usize;
    let mut at = 0;
    loop {
        let rest = &html[at..];
        let closes = rest.find(&close)?;
        if let Some(opens) = rest[..closes].find(&open) {
            at += opens + open.len();
            if html[at..].starts_with([' ', '>', '/']) {
                depth += 1;
            }
            continue;
        }

        at += closes + close.len();
        depth -= 1;
        if depth == 0 {
            return Some(at);
        }
    }
}

/// A row put after the header row has to land in the body and never inside `<thead>`.
fn past_section_boundary(html: &str, mut at: usize) -> usize {
    let next = |at: usize| {
        let rest = html[at..].trim_start();
        (html.len() - rest.len(), rest)
    };

    let (start, rest) = next(at);
    if let Some(close) = ["</thead>", "</tbody>"]
        .into_iter()
        .find(|close| rest.starts_with(close))
    {
        at = start + close.len();
    }

    let (start, rest) = next(at);
    if rest.starts_with("<tbody")
        && let Some(end) = rest.find('>')
    {
        at = start + end + 1;
    }

    at
}
