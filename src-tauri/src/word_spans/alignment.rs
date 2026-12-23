//! Which deleted line became which added one.

use super::deadline::WordDiffDeadline;
use std::collections::HashMap;

/// The most entries the score table may have, which is 64 KiB of them.
const SCORES_MAX: usize = 16_384;

/// The strongest set of pairs that preserves source order, each an index into `old`
/// and one into `new`. The first plausible line can be an insertion sharing the
/// same boilerplate, so every order-preserving set is weighed.
///
/// Larger replacements keep a linear scan.
pub(super) fn align(
    old: &[&str],
    new: &[&str],
    deadline: &WordDiffDeadline,
) -> Vec<(usize, usize)> {
    let cells = (old.len() + 1) * (new.len() + 1);
    if cells > SCORES_MAX || (old.len() == 1 && new.len() == 1) {
        return align_in_one_scan(old, new, deadline);
    }

    align_by_score(old, new, deadline)
}

/// Pair the lines as they come, skipping the surplus side first on a mismatch.
fn align_in_one_scan(
    old: &[&str],
    new: &[&str],
    deadline: &WordDiffDeadline,
) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() && !deadline.is_past() {
        if Words::of(old[i]).similarity(&Words::of(new[j])) > 0 {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else {
            let order = (old.len() - i).cmp(&(new.len() - j));
            i += usize::from(!order.is_lt());
            j += usize::from(!order.is_gt());
        }
    }

    pairs
}

fn align_by_score(old: &[&str], new: &[&str], deadline: &WordDiffDeadline) -> Vec<(usize, usize)> {
    let before: Vec<Words<'_>> = old.iter().map(|line| Words::of(line)).collect();
    let after: Vec<Words<'_>> = new.iter().map(|line| Words::of(line)).collect();
    let width = new.len() + 1;
    let mut scores = vec![0; (old.len() + 1) * width];
    for (i, left) in before.iter().enumerate().rev() {
        if deadline.is_past() {
            return Vec::new();
        }

        for (j, right) in after.iter().enumerate().rev() {
            let at = i * width + j;
            let matched = left.similarity(right) + scores[at + width + 1];
            scores[at] = matched.max(scores[at + width]).max(scores[at + 1]);
        }
    }

    let mut pairs = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        let at = i * width + j;
        if scores[at] == scores[at + width] {
            i += 1;
        } else if scores[at] == scores[at + 1] {
            j += 1;
        } else {
            pairs.push((i, j));
            i += 1;
            j += 1;
        }
    }

    pairs
}

/// How many times a line says each of its words.
struct Words<'a> {
    counts: HashMap<&'a str, usize>,
    bytes: usize,
}

impl<'a> Words<'a> {
    fn of(line: &'a str) -> Self {
        let mut counts = HashMap::new();
        let mut bytes = 0;
        for word in line
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
        {
            *counts.entry(word).or_insert(0) += 1;
            bytes += word.len();
        }

        Self { counts, bytes }
    }

    /// Require 40% word overlap with the smaller side. Rank by shared word
    /// bytes first, then by proportion. Proportion alone lets a short insertion
    /// beat a field whose value grew longer.
    fn similarity(&self, other: &Self) -> u32 {
        if self.bytes == 0 && other.bytes == 0 {
            return 1;
        }

        let shared: usize = self
            .counts
            .iter()
            .filter_map(|(word, count)| {
                let both = count.min(other.counts.get(word)?);
                Some(both * word.len())
            })
            .sum();
        if shared * 5 < self.bytes.min(other.bytes) * 2 {
            return 0;
        }

        let proportion = 1_000 * shared / (self.bytes + other.bytes);
        u32::try_from(1_000 * shared + proportion).expect("a refined line fits in 500 bytes")
    }
}
