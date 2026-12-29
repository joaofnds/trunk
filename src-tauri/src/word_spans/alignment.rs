use std::collections::HashMap;

use super::budget::WordDiffDeadline;

const SCORES_MAX: usize = 16_384;
const LEAST_SHARED_PERCENT: usize = 40;

/// The first plausible line can be an insertion sharing the same boilerplate, so every
/// order-preserving set is weighed.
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

fn align_in_one_scan(
    old: &[&str],
    new: &[&str],
    deadline: &WordDiffDeadline,
) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let (mut old_index, mut new_index) = (0, 0);
    while old_index < old.len() && new_index < new.len() && !deadline.is_past() {
        if Words::of(old[old_index]).similarity(&Words::of(new[new_index])) > 0 {
            pairs.push((old_index, new_index));
            old_index += 1;
            new_index += 1;
        } else {
            let order = (old.len() - old_index).cmp(&(new.len() - new_index));
            old_index += usize::from(!order.is_lt());
            new_index += usize::from(!order.is_gt());
        }
    }

    pairs
}

fn align_by_score(old: &[&str], new: &[&str], deadline: &WordDiffDeadline) -> Vec<(usize, usize)> {
    let before: Vec<Words<'_>> = old.iter().map(|line| Words::of(line)).collect();
    let after: Vec<Words<'_>> = new.iter().map(|line| Words::of(line)).collect();
    let width = new.len() + 1;
    let mut scores = vec![0; (old.len() + 1) * width];
    for (old_index, left) in before.iter().enumerate().rev() {
        if deadline.is_past() {
            return Vec::new();
        }

        for (new_index, right) in after.iter().enumerate().rev() {
            let at = old_index * width + new_index;
            let matched = left.similarity(right) + scores[at + width + 1];
            scores[at] = matched.max(scores[at + width]).max(scores[at + 1]);
        }
    }

    let mut pairs = Vec::new();
    let (mut old_index, mut new_index) = (0, 0);
    while old_index < old.len() && new_index < new.len() {
        let at = old_index * width + new_index;
        if scores[at] == scores[at + width] {
            old_index += 1;
        } else if scores[at] == scores[at + 1] {
            new_index += 1;
        } else {
            pairs.push((old_index, new_index));
            old_index += 1;
            new_index += 1;
        }
    }

    pairs
}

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

    /// Rank by shared word bytes first, then by proportion. Proportion alone lets a short
    /// insertion beat a field whose value grew longer.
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
        if shared * 100 < self.bytes.min(other.bytes) * LEAST_SHARED_PERCENT {
            return 0;
        }

        let proportion = 1_000 * shared / (self.bytes + other.bytes);

        u32::try_from(1_000 * shared + proportion).expect("a refined line fits in 500 bytes")
    }
}
