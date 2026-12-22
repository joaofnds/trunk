//! What a press on shown lines reaches: the uncommitted changes that wrote or
//! replaced them, and the history starts their committed text stands on.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use git2::Oid;
use serde::{Serialize, Serializer};

use crate::error::TrunkError;
use crate::line_origin::{
    HistoryStart, Hunk, LineOrigin, OriginOptions, UncommittedChange, UncommittedVersion, Version,
    hunks, line_origins,
};

/// The walk from shown lines down to the commits below them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    /// Each uncommitted change the walk passed through a hunk of, the shown
    /// file's own change first.
    pub steps: Vec<PressStep>,
    /// Each history start the walk reached, in the order it reached them.
    pub starts: Vec<PressStart>,
}

/// An uncommitted change the walk passed through: one that wrote a pressed line, or
/// owns a hunk between two of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PressStep {
    pub change: UncommittedChange,
}

/// A commit's file the walk reached, with the lines of it the press follows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PressStart {
    #[serde(serialize_with = "full_id")]
    pub commit: Oid,
    pub path: String,
    /// The block of lines followed there, from the first line held or replaced to
    /// the last, so a selection is followed as one block, as it is outside a
    /// merge. None where the walk reached the start only between two lines, as
    /// for a line typed into an unchanged file.
    #[serde(serialize_with = "span")]
    pub lines: Option<RangeInclusive<u32>>,
}

fn full_id<S: Serializer>(commit: &Oid, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(commit)
}

/// The block as `{first, last}`, as the views send ranges of lines, or null.
#[expect(
    clippy::ref_option,
    reason = "serde's serialize_with hands the field over by reference"
)]
fn span<S: Serializer>(
    lines: &Option<RangeInclusive<u32>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Span {
        first: u32,
        last: u32,
    }
    lines
        .as_ref()
        .map(|lines| Span {
            first: *lines.start(),
            last: *lines.end(),
        })
        .serialize(serializer)
}

/// The press on `lines` of `version`, numbered from 1.
///
/// # Errors
///
/// Returns `invalid_range` when `lines` is no range of `version`'s lines, and
/// libgit2's error when a diff cannot be computed.
pub fn press(
    version: &Version,
    lines: RangeInclusive<u32>,
    options: OriginOptions,
) -> Result<Press, TrunkError> {
    let (first, last) = (*lines.start(), *lines.end());
    if first == 0 || first > last || last > version.line_count() {
        return Err(TrunkError::new(
            "invalid_range",
            format!(
                "Lines {first} to {last} are no range of a file of {} lines.",
                version.line_count()
            ),
        ));
    }
    let mut carried = Carried::default();
    // Between each two selected lines, so a deletion inside the selection is
    // reached.
    for position in *lines.start()..*lines.end() {
        carried.position(position);
    }
    for line in lines {
        carried.line(line);
    }

    let mut walk = Walk::new(options);
    walk.visit(version, carried)?;
    Ok(walk.press())
}

/// The history starts File history follows for `version`: each start that holds
/// one of its lines, or, where none does, each start below it.
///
/// # Errors
///
/// Returns libgit2's error when a diff cannot be computed.
pub fn file_history_starts(version: &Version) -> Result<Vec<(Oid, String)>, TrunkError> {
    let exact = OriginOptions {
        ignore_whitespace: false,
    };
    let mut holding = Vec::new();
    for origin in line_origins(version, exact)?.iter() {
        if let LineOrigin::Held { commit, path, .. } = origin
            && !holding.contains(&(commit, path.clone()))
        {
            holding.push((commit, path));
        }
    }
    if !holding.is_empty() {
        return Ok(holding);
    }

    let mut below = Vec::new();
    starts_below(version, &mut below);
    Ok(below)
}

fn starts_below(version: &Version, starts: &mut Vec<(Oid, String)>) {
    match version {
        Version::Start(start) => starts.push((start.commit, start.path.clone())),
        Version::Uncommitted(version) => {
            for below in &version.below {
                starts_below(below, starts);
            }
        }
    }
}

/// What the walk carries into one version: lines, and positions, a position `p`
/// lying between line `p` and line `p + 1`.
#[derive(Debug, Clone, Default)]
struct Carried {
    lines: BTreeSet<u32>,
    positions: BTreeSet<u32>,
}

impl Carried {
    fn line(&mut self, line: u32) {
        self.lines.insert(line);
    }

    fn position(&mut self, position: u32) {
        self.positions.insert(position);
    }

    fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.positions.is_empty()
    }

    /// What `hunk` replaced: its removed lines and the positions between them, as
    /// a press carries the positions between its lines, or the position where it
    /// added lines when it removed none.
    fn replaced_by(&mut self, hunk: &Hunk) {
        if hunk.old_lines == 0 {
            self.position(hunk.old_start);
            return;
        }
        let last = hunk.old_start + hunk.old_lines - 1;
        for line in hunk.old_start..=last {
            self.line(line);
        }
        for position in hunk.old_start..last {
            self.position(position);
        }
    }
}

struct Reached {
    commit: Oid,
    path: String,
    lines: BTreeSet<u32>,
}

struct Walk {
    options: OriginOptions,
    steps: Vec<PressStep>,
    starts: Vec<Reached>,
}

impl Walk {
    const fn new(options: OriginOptions) -> Self {
        Self {
            options,
            steps: Vec::new(),
            starts: Vec::new(),
        }
    }

    fn press(self) -> Press {
        Press {
            steps: self.steps,
            starts: self
                .starts
                .into_iter()
                .map(|reached| PressStart {
                    commit: reached.commit,
                    path: reached.path,
                    lines: reached
                        .lines
                        .first()
                        .zip(reached.lines.last())
                        .map(|(&first, &last)| first..=last),
                })
                .collect(),
        }
    }

    /// Carries `carried` into `version`.
    fn visit(&mut self, version: &Version, carried: Carried) -> Result<(), TrunkError> {
        match version {
            Version::Start(start) => {
                self.reach(start, carried);
                Ok(())
            }
            Version::Uncommitted(uncommitted) => self.step(uncommitted, carried),
        }
    }

    /// A position ends at a start, which holds no change to follow it into. Each
    /// start sits below one version, so the walk reaches it once.
    fn reach(&mut self, start: &HistoryStart, carried: Carried) {
        self.starts.push(Reached {
            commit: start.commit,
            path: start.path.clone(),
            lines: carried.lines,
        });
    }

    /// Carries `carried` through `version`'s change into each version below.
    ///
    /// A line any version below keeps goes to the first that keeps it. Otherwise
    /// the change wrote it, and what it replaced is carried against each version
    /// below. A position goes on to each version below, from what a hunk replaced
    /// where it touches one the change owns. A hunk a merged-in commit made is that
    /// commit's to follow, so the position passes it by.
    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
    fn step(&mut self, version: &UncommittedVersion, carried: Carried) -> Result<(), TrunkError> {
        let diffs = version
            .below
            .iter()
            .map(|below| hunks(below.text(), &version.text, self.options).map(Diff::new))
            .collect::<Result<Vec<_>, _>>()?;
        let mut below = vec![Carried::default(); diffs.len()];
        // Each hunk of each diff whose replaced lines go below, carried once however
        // many lines it wrote, so a large hunk costs its size and not its size squared.
        let mut replacing = vec![BTreeSet::new(); diffs.len()];
        let mut wrote = false;
        let mut owns_position = false;

        for &line in &carried.lines {
            if let Some(keeper) = diffs.iter().position(|diff| diff.adding(line).is_none()) {
                below[keeper].line(diffs[keeper].old_of(line));
                continue;
            }
            wrote = true;
            for (index, diff) in diffs.iter().enumerate() {
                let Some(hunk) = diff.adding(line) else {
                    continue;
                };
                replacing[index].insert(hunk);
            }
        }

        for &position in &carried.positions {
            let owned = owned_at(&diffs, position);
            owns_position |= owned.is_some();
            for (index, diff) in diffs.iter().enumerate() {
                match (diff.touching(position), owned) {
                    (Some(hunk), Some(_)) => {
                        replacing[index].insert(hunk);
                    }
                    (Some(hunk), None) => {
                        below[index].position(beside(&diff.hunks[hunk], position));
                    }
                    (None, _) => below[index].position(diff.old_of(position)),
                }
            }
        }

        for ((below, replacing), diff) in below.iter_mut().zip(&replacing).zip(&diffs) {
            for &hunk in replacing {
                below.replaced_by(&diff.hunks[hunk]);
            }
        }

        if wrote || owns_position {
            self.steps.push(PressStep {
                change: version.change,
            });
        }
        for (version, carried) in version.below.iter().zip(below) {
            if !carried.is_empty() {
                self.visit(version, carried)?;
            }
        }
        Ok(())
    }
}

/// The hunk of the first version below's diff that is the change's own at
/// `position`: every version below has a hunk there, and none keeps the lines it
/// adds. Otherwise a merged-in commit made the change, and the step lists nothing.
fn owned_at(diffs: &[Diff], position: u32) -> Option<usize> {
    let (first, others) = diffs.split_first()?;
    let hunk = first.touching(position)?;
    if others.iter().any(|diff| diff.touching(position).is_none()) {
        return None;
    }
    let added = &first.hunks[hunk];
    let kept_elsewhere = (added.new_start..added.new_start + added.new_lines)
        .any(|line| others.iter().any(|diff| diff.adding(line).is_none()));
    (!kept_elsewhere).then_some(hunk)
}

/// One diff's hunks, in the order they sit in the new text, with the lines
/// removed and added before each, so a line or position finds its hunk by binary
/// search and a large file walks in time near linear in its hunks.
struct Diff {
    hunks: Vec<Hunk>,
    /// The lines removed and added by the hunks before each, and by all of them
    /// last.
    before: Vec<(u32, u32)>,
}

impl Diff {
    fn new(hunks: Vec<Hunk>) -> Self {
        let mut before = Vec::with_capacity(hunks.len() + 1);
        let mut totals = (0, 0);
        before.push(totals);
        for hunk in &hunks {
            totals = (totals.0 + hunk.old_lines, totals.1 + hunk.new_lines);
            before.push(totals);
        }
        Self { hunks, before }
    }

    /// The hunk that adds new line `line`.
    fn adding(&self, line: u32) -> Option<usize> {
        let from = self
            .hunks
            .partition_point(|hunk| hunk.new_start + hunk.new_lines <= line);
        self.hunks[from..]
            .iter()
            .take_while(|hunk| hunk.new_start <= line)
            .position(|hunk| hunk.new_lines > 0 && line < hunk.new_start + hunk.new_lines)
            .map(|at| from + at)
    }

    /// The hunk at new position `position`: inside or at either edge of its added
    /// lines, or where it removed lines and added none.
    fn touching(&self, position: u32) -> Option<usize> {
        let from = self
            .hunks
            .partition_point(|hunk| last_touched(hunk) < position);
        self.hunks[from..]
            .iter()
            .take_while(|hunk| first_touched(hunk) <= position)
            .position(|hunk| first_touched(hunk) <= position && position <= last_touched(hunk))
            .map(|at| from + at)
    }

    /// The old line or position of a new line or position no hunk adds or
    /// touches.
    fn old_of(&self, new: u32) -> u32 {
        let before = self.hunks.partition_point(|hunk| {
            if hunk.new_lines == 0 {
                hunk.new_start < new
            } else {
                hunk.new_start + hunk.new_lines <= new
            }
        });
        let (removed, added) = self.before[before];
        new - added + removed
    }
}

/// The old position beside `hunk`'s removed lines, on the side new position
/// `position` sits of its added lines.
const fn beside(hunk: &Hunk, position: u32) -> u32 {
    let before = hunk.old_first() - 1;
    if position < hunk.new_first() {
        before
    } else {
        before + hunk.old_lines
    }
}

/// The first position a hunk touches: the one before its added lines, or the one
/// where it removed lines and added none.
const fn first_touched(hunk: &Hunk) -> u32 {
    if hunk.new_lines == 0 {
        hunk.new_start
    } else {
        hunk.new_start - 1
    }
}

/// The last position a hunk touches: the one before its last added line, or the one
/// where it removed lines and added none.
const fn last_touched(hunk: &Hunk) -> u32 {
    if hunk.new_lines == 0 {
        hunk.new_start
    } else {
        hunk.new_start + hunk.new_lines - 1
    }
}

/// The most ranges of lines one `git blame` run credits. Past it the ranges join into
/// one, since crediting lines no one asked for costs less than an argument list too
/// long to run.
pub const MAX_RANGES: usize = 256;

/// `lines` as the fewest ranges of consecutive lines, joined into one past
/// [`MAX_RANGES`].
#[must_use]
pub fn ranges(lines: &BTreeSet<u32>) -> Vec<RangeInclusive<u32>> {
    let mut ranges: Vec<RangeInclusive<u32>> = Vec::new();
    for &line in lines {
        match ranges.last_mut() {
            Some(last) if *last.end() + 1 == line => *last = *last.start()..=line,
            _ => ranges.push(line..=line),
        }
    }
    if ranges.len() > MAX_RANGES
        && let (Some(first), Some(last)) = (lines.first(), lines.last())
    {
        return std::iter::once(*first..=*last).collect();
    }

    ranges
}

#[cfg(test)]
mod tests;
