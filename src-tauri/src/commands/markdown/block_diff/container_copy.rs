//! A container's HTML with some of its leaves tinted, rewritten, joined by
//! removed ones or folded away.
//!
//! The changes are collected first and written in one pass, so a large table
//! costs its own length however many of its rows changed, and no change can move
//! or rewrite the element another one is looking for.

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
    /// Where the leaf's element is. A leaf whose element cannot be found is copied
    /// as it stands, since a plain copy beats a corrupted one.
    element: Option<Range<usize>>,
    shown: Shown,
    removed_before: Vec<&'a Leaf>,
}

enum Shown {
    AsItIs,
    Tinted(Tint),
    /// Replaced by a copy with its words marked.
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

    /// Whether `marked` can stand in for the leaf: its element was found, and the
    /// copy is the same element. A header row renders on its own inside a
    /// `<thead>`, which would nest in the container's.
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

    /// Show a removed leaf in front of the leaf `at`, or after them all. `None`
    /// where there is no element to put it beside.
    pub(super) fn insert_removed(&mut self, removed: &'a Leaf, at: usize) -> Option<()> {
        let beside = self.leaves.get(at).or_else(|| self.leaves.last())?;
        beside.element.as_ref()?;
        removed.raw_html.find('>')?;

        match self.leaves.get_mut(at) {
            Some(copy) => copy.removed_before.push(removed),
            None => self.removed_at_the_end.push(removed),
        }

        Some(())
    }

    pub(super) fn whole(&self) -> String {
        self.write(&vec![Folded::Shown; self.leaves.len()])
    }

    /// The copy without the leaves `keep` leaves out, and a note in place of each
    /// run of them. `None` when none of them can be found to hide.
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
    /// The first of a run of this many hidden leaves.
    Note(usize),
}

impl LeafCopy<'_> {
    /// The tint goes on the element the leaf's own tag opens. The container can
    /// share the leaf's source position, and the sanitizer keeps a tint on a leaf
    /// alone.
    fn write(&self, out: &mut String, element: &str) {
        match &self.shown {
            Shown::AsItIs => out.push_str(element),
            Shown::Marked(marked) => out.push_str(marked),
            Shown::Tinted(tint) => {
                let (open, rest) = element.split_at(1 + self.leaf.tag.len());
                let _ = write!(out, "{open} class=\"{}\"{rest}", tint.class());
            }
        }
    }
}

fn write_removed(out: &mut String, removed: &[&Leaf]) {
    if removed.is_empty() {
        return;
    }

    for leaf in removed {
        let html = leaf.raw_html.trim();
        let (open, rest) = html.split_at(html.find('>').unwrap_or(html.len()));
        let _ = write!(out, "\n{open} class=\"{}\"{rest}", Tint::Removed.class());
    }
    out.push('\n');
}

/// The note in place of a run of hidden leaves, shaped to sit inside the leaf's
/// own container: an item of a list, or a row spanning a table.
fn write_note(out: &mut String, leaf: &Leaf, hidden: usize) {
    let label = format!("{hidden} item{} hidden", if hidden == 1 { "" } else { "s" });
    let _ = if leaf.tag == "tr" {
        let columns = leaf
            .raw_html
            .matches("<td")
            .count()
            .max(leaf.raw_html.matches("<th").count())
            .max(1);
        write!(
            out,
            "<tr class=\"{FOLD_NOTE_CLASS}\"><td colspan=\"{columns}\">{label}</td></tr>"
        )
    } else {
        write!(out, "<li class=\"{FOLD_NOTE_CLASS}\">{label}</li>")
    };
}

/// The bytes of a leaf's element, looking from `from` on.
///
/// The tag and the source position have to match together, because a one-item list
/// gives the `<ul>` and its only `<li>` the same position.
fn element_of(html: &str, leaf: &Leaf, from: usize) -> Option<Range<usize>> {
    if leaf.tag.is_empty() {
        return None;
    }

    let opening = format!("<{} data-sourcepos=\"{}\"", leaf.tag, leaf.sourcepos);
    let start = from + html[from..].find(&opening)?;

    Some(start..start + element_length(&html[start..], leaf)?)
}

/// How far the element `leaf` renders as runs from where `html` opens with it, past any
/// of the same tag inside it.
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

/// Step over a closing table section and into the next one, so a row put after the
/// header row lands in the body and never inside `<thead>`.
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
