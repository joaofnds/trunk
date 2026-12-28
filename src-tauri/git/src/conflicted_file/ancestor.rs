use std::ops::Range;

use super::MergeRegion;
use super::line_runs::{Compared, changed_runs};
use super::pieces::split_lines;

#[derive(Debug, Clone, Copy)]
pub struct ShownConflict<'a> {
    pub ordinal: usize,
    pub ours: &'a [String],
    pub theirs: &'a [String],
}

/// The lines of `ancestor` the conflict's two sides were written over, which are the
/// lines git puts between them when it is told to. None where the file no longer holds
/// the conflict as shown.
///
/// # Errors
///
/// Returns the git error when a side will not diff against `ancestor`.
pub fn ancestor_of<'a>(
    shown: ShownConflict<'_>,
    regions: &[MergeRegion],
    ancestor: &'a str,
) -> Result<Option<Vec<&'a str>>, git2::Error> {
    let conflict = regions
        .iter()
        .enumerate()
        .filter(|(_, region)| matches!(region, MergeRegion::Conflict { .. }))
        .nth(shown.ordinal)
        .filter(|(_, region)| region.ours() == shown.ours && region.theirs() == shown.theirs);
    let Some((at, _)) = conflict else {
        return Ok(None);
    };

    let ancestor = without_final_newline(split_lines(ancestor));
    let under_ours = lines_under(MergeRegion::ours, regions, at, &ancestor)?;
    let under_theirs = lines_under(MergeRegion::theirs, regions, at, &ancestor)?;
    let start = under_ours.start.min(under_theirs.start);
    let end = under_ours.end.max(under_theirs.end);

    Ok(Some(ancestor[start..end].to_vec()))
}

fn lines_under(
    side: fn(&MergeRegion) -> &[String],
    regions: &[MergeRegion],
    at: usize,
    ancestor: &[&str],
) -> Result<Range<usize>, git2::Error> {
    let lines = regions.iter().flat_map(side).map(String::as_str).collect();
    let lines = without_final_newline(lines);
    let length_of = |regions: &[MergeRegion]| {
        let length = regions.iter().map(|region| side(region).len()).sum();
        lines.len().min(length)
    };
    let start = length_of(&regions[..at]);
    let end = length_of(&regions[..=at]);

    let runs = changed_runs(Compared {
        old: ancestor,
        new: &lines,
    })?;
    let last_run_by = |line: usize| runs.iter().rfind(|run| run.new.start <= line);
    let first = match last_run_by(start) {
        Some(run) if start <= run.new.end => run.old.start,
        Some(run) => run.old.end + (start - run.new.end),
        None => start,
    };
    let last = last_run_by(end).map_or(end, |run| run.old.end + end.saturating_sub(run.new.end));

    Ok(first..last)
}

/// Splitting leaves an empty line after a final newline, which would pair with a blank
/// line of the other version.
fn without_final_newline(mut lines: Vec<&str>) -> Vec<&str> {
    lines.pop_if(|last| last.is_empty());

    lines
}

#[cfg(test)]
mod tests;
