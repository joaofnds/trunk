//! Which blocks the changed lines reach.

use super::super::blocks::Block;
use super::lines::{ChangedLines, LineDiff, Sides};

pub(super) struct Touched {
    /// A flag for each block of each side.
    pub(super) blocks: Sides<Vec<bool>>,
    /// Whether a document with no block at all lost an edit, which no row shows.
    pub(super) lost_an_edit: bool,
}

pub(super) fn touched_blocks(
    blocks: &Sides<Vec<Block>>,
    lines: &LineDiff,
    changed: &Sides<ChangedLines>,
    before_text: &str,
    after_text: &str,
) -> Touched {
    let (mut before, before_lost) = touched_by(&blocks.before, &changed.before, before_text);
    let (mut after, after_lost) = touched_by(&blocks.after, &changed.after, after_text);
    spread(
        &mut before,
        &mut after,
        &counterparts(lines, &blocks.before, &blocks.after),
    );

    Touched {
        blocks: Sides { before, after },
        lost_an_edit: before_lost || after_lost,
    }
}

/// Which of one side's blocks its changed lines touch, and whether an edit had no
/// block to land on.
///
/// A changed line outside every block (a blank line, a link definition,
/// suppressed front matter) shows nowhere in the rendered view. A blank one is
/// ignored, and any other marks the block after it, or the last one, so the
/// change stays visible somewhere.
fn touched_by(blocks: &[Block], changed: &ChangedLines, text: &str) -> (Vec<bool>, bool) {
    let mut flags: Vec<bool> = blocks
        .iter()
        .map(|block| changed.touch(block.start_line, block.end_line))
        .collect();
    let lines: Vec<&str> = text.lines().collect();
    let mut lost_an_edit = false;

    for line in changed.iter() {
        if block_at(blocks, line).is_some() || lines[line as usize - 1].trim().is_empty() {
            continue;
        }

        match flags.len().checked_sub(1) {
            Some(last) => flags[blocks_up_to(blocks, line).min(last)] = true,
            None => lost_an_edit = true,
        }
    }

    (flags, lost_an_edit)
}

/// Which before block each after block is the same block as: some line pair the
/// diff called equal falls inside both. Not one to one, since a shifted boundary
/// pairs one block with two. A wholly new or wholly deleted block is in no pair.
fn counterparts(lines: &LineDiff, before: &[Block], after: &[Block]) -> Vec<(usize, usize)> {
    let mut pairs: Vec<(usize, usize)> = lines
        .matched()
        .filter_map(|(old, new)| block_at(before, old).zip(block_at(after, new)))
        .collect();
    pairs.sort_unstable();
    pairs.dedup();

    pairs
}

/// Touch both ends of every counterpart pair. The walk advances one side alone
/// when only its block is touched, which would leave the two sides a block apart
/// for the rest of the document. A shifted boundary chains pairs together, so this
/// repeats until nothing spreads, and at most once per pair.
fn spread(before: &mut [bool], after: &mut [bool], pairs: &[(usize, usize)]) {
    for _ in 0..=pairs.len() {
        let mut spread = false;
        for &(old, new) in pairs {
            if before[old] != after[new] {
                before[old] = true;
                after[new] = true;
                spread = true;
            }
        }

        if !spread {
            return;
        }
    }
}

/// The block whose span contains `line`. Blocks are disjoint and in order, so only
/// the last one starting at or before the line can.
fn block_at(blocks: &[Block], line: u32) -> Option<usize> {
    blocks_up_to(blocks, line)
        .checked_sub(1)
        .filter(|&at| line <= blocks[at].end_line)
}

/// How many blocks start at or before `line`, which is also the index of the
/// block after it.
fn blocks_up_to(blocks: &[Block], line: u32) -> usize {
    blocks.partition_point(|block| block.start_line <= line)
}

#[cfg(test)]
mod tests;
