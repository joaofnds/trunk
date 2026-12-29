use trunk_git::conflicted_file::{LineRun, MergeRegion};
use trunk_git::widen;

use crate::word_spans::{self, HunkWordDiff, LinePairing, WordDiffBudget};

pub(super) type Partners = Vec<Option<usize>>;

/// `None` where the sides agree, since each line then sits beside its own copy.
pub(super) fn in_merged_text(
    region: &MergeRegion,
    budget: &mut WordDiffBudget<'_>,
) -> Result<Option<Partners>, git2::Error> {
    let runs = region.differing_runs()?;
    if runs.is_empty() {
        return Ok(None);
    }

    let mut partners = Partners::with_capacity(region.ours().len());
    let mut shared_from = 0;
    for run in &runs {
        partners.extend((shared_from..run.new.start).map(Some));
        partners.extend(
            in_run(region, run, budget)
                .into_iter()
                .map(|partner| partner.map(|line| run.new.start + line)),
        );
        shared_from = run.new.end;
    }
    partners.extend((shared_from..region.theirs().len()).map(Some));

    Ok(Some(partners))
}

fn in_run(region: &MergeRegion, run: &LineRun, budget: &mut WordDiffBudget<'_>) -> Partners {
    let ours = &region.ours()[run.old.clone()];
    let theirs = &region.theirs()[run.new.clone()];

    budget
        .spend(|deadline| word_spans::between_sides(ours, theirs, deadline))
        .and_then(|diff| found_by(&diff, ours.len()))
        .unwrap_or_else(|| by_position(ours.len(), theirs.len()))
}

/// `None` where the word diff ran out of time before it paired any line.
pub(super) fn found_by(diff: &HunkWordDiff, ours_count: usize) -> Option<Partners> {
    if diff.pairing[0] == LinePairing::Unknown {
        return None;
    }

    Some(
        diff.pairing[..ours_count]
            .iter()
            .map(|verdict| partner_in_theirs(*verdict, ours_count))
            .collect(),
    )
}

fn partner_in_theirs(verdict: LinePairing, ours_count: usize) -> Option<usize> {
    match verdict {
        LinePairing::Partner { line } => Some(widen::index(line) - ours_count),
        LinePairing::Alone | LinePairing::Unknown => None,
    }
}

fn by_position(ours_count: usize, theirs_count: usize) -> Partners {
    (0..ours_count)
        .map(|line| (line < theirs_count).then_some(line))
        .collect()
}
