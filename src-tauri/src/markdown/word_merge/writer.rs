use std::fmt::Write;

use super::super::mark::Mark;
use super::super::tokens::{VOID_TAGS, tag_name};
use super::units::Unit;

#[derive(Default)]
pub(super) struct Writer {
    html: String,
    open: Vec<String>,
    marked: bool,
}

impl Writer {
    pub(super) fn copy(&mut self, units: &[Unit]) {
        write_units(&mut self.html, &mut self.open, units);
    }

    /// A block element is copied and what it holds is marked inside it, since a mark
    /// around the element paints nothing behind it. Whitespace alone is a reflow, which a
    /// mark would paint as a blank sliver, so it is copied. A picture has a mark of its own,
    /// which the window paints around it where words have theirs behind them.
    pub(super) fn mark(&mut self, units: &[Unit], mark: Mark) {
        let shares_a_mark = |one: &Unit, next: &Unit| {
            is_block_tag(one) == is_block_tag(next) && !is_picture(one) && !is_picture(next)
        };
        for part in units.chunk_by(shares_a_mark) {
            if is_block_tag(&part[0]) || part.iter().all(Unit::is_blank) {
                self.copy(part);
            } else {
                self.mark_words(part, mark);
            }
        }
    }

    /// Every open element is closed first, so the mark never straddles one.
    fn mark_words(&mut self, units: &[Unit], mark: Mark) {
        let (tag, class) = mark.word();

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

    /// `None` when the tags do not nest. The flag says whether a mark was written, since
    /// the document itself may hold the mark's class name as text.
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

/// Every element counts, since a mark around half of one, as when a heading changes its
/// level, reaches the page as whatever the browser makes of it.
pub(crate) fn is_balanced(html: &str) -> bool {
    let mut open: Vec<String> = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        let Some(length) = rest[start..].find('>') else {
            return false;
        };

        let tag = &rest[start..=start + length];
        rest = &rest[start + length + 1..];
        if stands_alone(tag) {
            continue;
        }

        if !tag.starts_with("</") {
            open.push(tag_name(tag));
        } else if open.pop() != Some(tag_name(tag)) {
            return false;
        }
    }

    open.is_empty()
}

/// An inline element is never a unit, since `units` keeps it as the context of its words.
fn is_block_tag(unit: &Unit) -> bool {
    unit.text.starts_with('<') && !stands_alone(&unit.text)
}

fn is_picture(unit: &Unit) -> bool {
    unit.text.starts_with('<') && tag_name(&unit.text) == "img"
}

fn stands_alone(tag: &str) -> bool {
    tag.starts_with("<!") || tag.ends_with("/>") || VOID_TAGS.contains(&tag_name(tag).as_str())
}
