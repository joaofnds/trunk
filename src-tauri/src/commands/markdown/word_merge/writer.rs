//! Writing units back as HTML, with the changed ones marked.

use super::super::tokens::{TagClass, classify_tag, tag_name};
use super::units::Unit;
use std::fmt::Write;

#[derive(Clone, Copy)]
pub(super) enum Mark {
    Deleted,
    Added,
}

impl Mark {
    const fn element(self) -> (&'static str, &'static str) {
        match self {
            Self::Deleted => ("del", "md-word-delete"),
            Self::Added => ("ins", "md-word-add"),
        }
    }
}

#[derive(Default)]
pub(super) struct Writer {
    html: String,
    /// The inline elements open where the next unit goes.
    open: Vec<String>,
    marked: bool,
}

impl Writer {
    pub(super) fn copy(&mut self, units: &[Unit]) {
        write_units(&mut self.html, &mut self.open, units);
    }

    /// Write the units inside one mark, closing every open element first so the
    /// mark never straddles one. Whitespace alone is a reflow, which a mark would
    /// paint as a blank sliver, so it is copied.
    pub(super) fn mark(&mut self, units: &[Unit], mark: Mark) {
        if units.iter().all(Unit::is_blank) {
            self.copy(units);
            return;
        }

        let (tag, class) = mark.element();
        move_into(&mut self.html, &mut self.open, &[]);
        let _ = write!(self.html, "<{tag} class=\"{class}\">");
        let mut inside = Vec::new();
        write_units(&mut self.html, &mut inside, units);
        move_into(&mut self.html, &mut inside, &[]);
        let _ = write!(self.html, "</{tag}>");
        self.marked = true;
    }

    pub(super) fn space(&mut self) {
        self.html.push(' ');
    }

    /// What was written and whether it holds a mark, or `None` when its tags do
    /// not nest. The flag is kept because the document itself may hold the mark's
    /// class name as text.
    pub(super) fn finish(mut self) -> Option<(String, bool)> {
        move_into(&mut self.html, &mut self.open, &[]);

        is_balanced(&self.html).then_some((self.html, self.marked))
    }
}

fn write_units(html: &mut String, open: &mut Vec<String>, units: &[Unit]) {
    for unit in units {
        move_into(html, open, &unit.context);
        html.push_str(&unit.text);
    }
}

/// Close and open inline elements until `target` are the ones open, keeping those
/// the two share.
fn move_into(html: &mut String, open: &mut Vec<String>, target: &[String]) {
    let shared = open
        .iter()
        .zip(target)
        .take_while(|(one, other)| one == other)
        .count();

    for tag in open.drain(shared..).rev() {
        let _ = write!(html, "</{}>", tag_name(&tag));
    }
    for tag in &target[shared..] {
        html.push_str(tag);
        open.push(tag.clone());
    }
}

/// Whether the fragment's inline tags nest.
pub(crate) fn is_balanced(html: &str) -> bool {
    let mut open: Vec<String> = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        let Some(length) = rest[start..].find('>') else {
            return false;
        };

        let tag = &rest[start..=start + length];
        rest = &rest[start + length + 1..];
        match classify_tag(tag) {
            TagClass::InlineOpen => open.push(tag_name(tag)),
            TagClass::InlineClose => {
                if open.pop() != Some(tag_name(tag)) {
                    return false;
                }
            }
            TagClass::Passthrough => {}
        }
    }

    open.is_empty()
}
