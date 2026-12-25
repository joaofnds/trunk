//! Lining the two sides' blocks up into rows.

use super::super::blocks::Block;
use super::MarkdownRow;
use super::changed::changed_row;
use super::folding::Window;
use super::lines::Sides;

/// Walk both sides in document order. Untouched blocks with the same kind and
/// source are the anchors, emitted unchanged. Between anchors the touched blocks
/// pair up in order, as the Source view pairs deleted and added lines.
///
/// An untouched block whose counterpart differs or is used up joins the touched
/// ones, because a boundary that moved across equal lines would otherwise
/// misalign every anchor after it. Blocks are compared by source, never by HTML,
/// which names each side's revision in its image URLs.
pub(super) fn rows(
    blocks: &Sides<Vec<Block>>,
    touched: &Sides<Vec<bool>>,
    ignore_whitespace: bool,
    window: &Window<'_>,
) -> Vec<MarkdownRow> {
    let mut before = blocks.before.iter().zip(&touched.before).peekable();
    let mut after = blocks.after.iter().zip(&touched.after).peekable();
    let mut rows = Rows {
        done: Vec::new(),
        pending: Sides {
            before: Vec::new(),
            after: Vec::new(),
        },
        window,
    };
    let mut anchored_to = 0;

    loop {
        if let Some((block, _)) = before.next_if(|(_, touched)| **touched) {
            rows.pending.before.push(block);
            continue;
        }

        if let Some((block, _)) = after.next_if(|(_, touched)| **touched) {
            rows.pending.after.push(block);
            continue;
        }

        match (before.next(), after.next()) {
            (None, None) => break,
            (Some((old, _)), Some((new, _))) if same_block(old, new, ignore_whitespace) => {
                rows.pair_pending(new.start_line);
                rows.done.push(unchanged(new));
                anchored_to = new.end_line;
            }
            (old, new) => {
                rows.pending.before.extend(old.map(|(block, _)| block));
                rows.pending.after.extend(new.map(|(block, _)| block));
            }
        }
    }
    rows.pair_pending(anchored_to + 1);

    rows.done
}

fn same_block(before: &Block, after: &Block, ignore_whitespace: bool) -> bool {
    if before.kind != after.kind {
        return false;
    }

    if ignore_whitespace {
        let characters = |block: &Block| -> String { block.source.split_whitespace().collect() };
        return characters(before) == characters(after);
    }

    before.source == after.source
}

struct Rows<'a> {
    done: Vec<MarkdownRow>,
    /// The blocks since the last anchor.
    pending: Sides<Vec<&'a Block>>,
    window: &'a Window<'a>,
}

impl Rows<'_> {
    /// Turn the pending blocks into rows, pairing them in order. Two blocks of
    /// different kinds stay a removed and an added row.
    ///
    /// `deletion_line` is the after-side line a deletion with nothing in its place
    /// sits at.
    fn pair_pending(&mut self, deletion_line: u32) {
        let before = std::mem::take(&mut self.pending.before);
        let after = std::mem::take(&mut self.pending.after);
        let paired = before.len().min(after.len());

        for (&old, &new) in before.iter().zip(&after) {
            if old.kind == new.kind {
                self.done.push(changed_row(old, new, self.window));
            } else {
                self.done.push(removed(old, new.start_line));
                self.done.push(added(new));
            }
        }

        let deletion_line = after.last().map_or(deletion_line, |block| block.end_line);
        self.done.extend(
            before[paired..]
                .iter()
                .map(|block| removed(block, deletion_line)),
        );
        self.done
            .extend(after[paired..].iter().map(|block| added(block)));
    }
}

/// `block` is the after side's, since the row's span counts that side's lines.
fn unchanged(block: &Block) -> MarkdownRow {
    MarkdownRow::Unchanged {
        html: block.html.clone(),
        block_kind: block.kind.clone(),
        after_start: block.start_line,
        after_end: block.end_line,
    }
}

fn removed(block: &Block, after_anchor: u32) -> MarkdownRow {
    MarkdownRow::Removed {
        html: block.html.clone(),
        before_start: block.start_line,
        before_end: block.end_line,
        after_anchor,
    }
}

fn added(block: &Block) -> MarkdownRow {
    MarkdownRow::Added {
        html: block.html.clone(),
        after_start: block.start_line,
        after_end: block.end_line,
    }
}
