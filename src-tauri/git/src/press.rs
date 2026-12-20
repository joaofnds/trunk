//! What a press on shown lines reaches: the uncommitted changes that wrote or
//! replaced them, and the history starts their committed text stands on.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use git2::Oid;
use serde::{Serialize, Serializer};

use crate::error::TrunkError;
use crate::line_origin::{
    HistoryStart, Hunk, LineOrigin, OriginOptions, UncommittedChange, UncommittedVersion, Version,
    hunks, line_origins,
};

/// The most lines a listed hunk carries on each side. Its counts stay true.
pub const MAX_HUNK_LINES: usize = 200;

/// The most hunks a step lists, the first ones in the file. Its count stays true.
pub const MAX_STEP_HUNKS: usize = 100;

/// The walk from shown lines down to the commits below them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    /// Each uncommitted change the walk passed through a hunk of, the shown
    /// file's own change first.
    pub steps: Vec<PressStep>,
    /// Each history start the walk reached, in the order it reached them.
    pub starts: Vec<PressStart>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PressStep {
    pub change: UncommittedChange,
    /// Whether the change wrote text the view shows, rather than text a later
    /// change replaced.
    pub wrote_shown: bool,
    /// The hunks the walk passed through, at most [`MAX_STEP_HUNKS`] of them.
    pub hunks: Vec<StepHunk>,
    /// How many hunks the walk passed through.
    pub hunk_count: usize,
}

/// A hunk of the diff a view draws for a change, numbered as libgit2 numbers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StepHunk {
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    /// The removed lines, at most [`MAX_HUNK_LINES`] of them.
    pub removed: Vec<String>,
    /// The added lines, at most [`MAX_HUNK_LINES`] of them.
    pub added: Vec<String>,
}

/// A commit's file the walk reached, with the lines of it the press follows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PressStart {
    #[serde(serialize_with = "full_id")]
    pub commit: Oid,
    pub path: String,
    /// The lines held or replaced there, empty where the walk reached the start
    /// only between two lines, as for a line typed into an unchanged file.
    #[serde(serialize_with = "spans")]
    pub lines: Vec<RangeInclusive<u32>>,
}

fn full_id<S: Serializer>(commit: &Oid, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(commit)
}

/// Each range as `{first, last}`, as the views send ranges of lines.
fn spans<S: Serializer>(lines: &[RangeInclusive<u32>], serializer: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Span {
        first: u32,
        last: u32,
    }
    serializer.collect_seq(lines.iter().map(|lines| Span {
        first: *lines.start(),
        last: *lines.end(),
    }))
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
        carried.line(line, true);
    }

    let mut walk = Walk {
        options,
        steps: Vec::new(),
        starts: Vec::new(),
    };
    walk.visit(version, carried)?;

    Ok(Press {
        steps: walk.steps,
        starts: walk
            .starts
            .into_iter()
            .map(|reached| PressStart {
                commit: reached.commit,
                path: reached.path,
                lines: ranges(&reached.lines),
            })
            .collect(),
    })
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

/// What the walk carries into one version: lines, each marked when its text is
/// the text the view shows, and positions, a position `p` lying between line `p`
/// and line `p + 1`.
#[derive(Debug, Clone, Default)]
struct Carried {
    lines: BTreeMap<u32, bool>,
    positions: BTreeSet<u32>,
}

impl Carried {
    fn line(&mut self, line: u32, shown: bool) {
        *self.lines.entry(line).or_default() |= shown;
    }

    fn position(&mut self, position: u32) {
        self.positions.insert(position);
    }

    fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.positions.is_empty()
    }

    /// What `hunk` replaced: its removed lines, or the position where it added
    /// lines when it removed none.
    fn replaced_by(&mut self, hunk: &Hunk) {
        if hunk.old_lines == 0 {
            self.position(hunk.old_start);
            return;
        }
        for line in hunk.old_start..hunk.old_start + hunk.old_lines {
            self.line(line, false);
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
    fn visit(&mut self, version: &Version, carried: Carried) -> Result<(), TrunkError> {
        match version {
            Version::Start(start) => {
                self.reach(start, carried);
                Ok(())
            }
            Version::Uncommitted(version) => self.step(version, carried),
        }
    }

    /// A position ends at a start, which holds no change to follow it into. Each
    /// start sits below one version, so the walk reaches it once.
    fn reach(&mut self, start: &HistoryStart, carried: Carried) {
        self.starts.push(Reached {
            commit: start.commit,
            path: start.path.clone(),
            lines: carried.lines.into_keys().collect(),
        });
    }

    /// Carries `carried` through `version`'s change into each version below.
    ///
    /// A line any version below keeps goes to the first that keeps it. Otherwise
    /// the change wrote it, and what it replaced is carried against each version
    /// below. A position goes on to each version below, from what a hunk replaced
    /// where it touches one the change owns. A hunk a merged-in commit made is that
    /// commit's to follow, so the position passes it by.
    fn step(&mut self, version: &UncommittedVersion, carried: Carried) -> Result<(), TrunkError> {
        let diffs = version
            .below
            .iter()
            .map(|below| hunks(below.text(), &version.text, self.options).map(Diff::new))
            .collect::<Result<Vec<_>, _>>()?;
        let mut below = vec![Carried::default(); diffs.len()];
        let mut listed = BTreeSet::new();
        let mut wrote = false;
        let mut wrote_shown = false;

        for (&line, &shown) in &carried.lines {
            if let Some(keeper) = diffs.iter().position(|diff| diff.adding(line).is_none()) {
                below[keeper].line(diffs[keeper].old_of(line), shown);
                continue;
            }
            wrote = true;
            wrote_shown |= shown;
            for (at, diff) in diffs.iter().enumerate() {
                let Some(hunk) = diff.adding(line) else {
                    continue;
                };
                if at == 0 {
                    listed.insert(hunk);
                }
                below[at].replaced_by(&diff.hunks[hunk]);
            }
        }

        for &position in &carried.positions {
            let owned = owned_at(&diffs, position);
            if let Some(hunk) = owned {
                listed.insert(hunk);
            }
            for (at, diff) in diffs.iter().enumerate() {
                match (diff.touching(position), owned) {
                    (Some(hunk), Some(_)) => below[at].replaced_by(&diff.hunks[hunk]),
                    (Some(hunk), None) => below[at].position(beside(&diff.hunks[hunk], position)),
                    (None, _) => below[at].position(diff.old_of(position)),
                }
            }
        }

        if wrote || !listed.is_empty() {
            let old = version.below.first().map_or(&[][..], Version::text);
            self.steps.push(PressStep {
                change: version.change,
                wrote_shown,
                hunk_count: listed.len(),
                hunks: {
                    let (old, new) = (LineStarts::of(old), LineStarts::of(&version.text));
                    listed
                        .iter()
                        .take(MAX_STEP_HUNKS)
                        .map(|&hunk| step_hunk(&old, &new, &diffs[0].hunks[hunk]))
                        .collect()
                },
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

fn step_hunk(old: &LineStarts, new: &LineStarts, hunk: &Hunk) -> StepHunk {
    StepHunk {
        old_start: hunk.old_start,
        old_lines: hunk.old_lines,
        new_start: hunk.new_start,
        new_lines: hunk.new_lines,
        removed: old.lines(hunk.old_first(), hunk.old_lines),
        added: new.lines(hunk.new_first(), hunk.new_lines),
    }
}

/// A text with where each of its lines starts, so each listed hunk reads its lines
/// without splitting the text again.
struct LineStarts<'a> {
    text: &'a [u8],
    starts: Vec<usize>,
}

impl<'a> LineStarts<'a> {
    fn of(text: &'a [u8]) -> Self {
        let breaks = text
            .iter()
            .enumerate()
            .filter(|&(_, byte)| *byte == b'\n')
            .map(|(at, _)| at + 1);
        Self {
            text,
            starts: std::iter::once(0).chain(breaks).collect(),
        }
    }

    /// Up to [`MAX_HUNK_LINES`] of the `count` lines from line `first`.
    fn lines(&self, first: u32, count: u32) -> Vec<String> {
        let first = first as usize - 1;
        let count = (count as usize).min(MAX_HUNK_LINES);
        self.starts
            .iter()
            .skip(first)
            .take(count)
            .map(|&start| {
                let line = &self.text[start..];
                let end = line
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .unwrap_or(line.len());
                String::from_utf8_lossy(&line[..end]).into_owned()
            })
            .collect()
    }
}

/// The most ranges of lines one git run follows. Past it the ranges join into one,
/// since following lines no one asked for costs less than an argument list too long
/// to run.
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
mod tests {
    use std::collections::BTreeSet;
    use std::ops::RangeInclusive;

    use git2::Oid;

    use super::{Diff, MAX_HUNK_LINES, MAX_RANGES, MAX_STEP_HUNKS, Press, press, ranges};
    use crate::line_origin::{
        HistoryStart, Hunk, OriginOptions, UncommittedChange, UncommittedVersion, Version, hunks,
    };

    const EXACT: OriginOptions = OriginOptions {
        ignore_whitespace: false,
    };
    const IGNORING_WHITESPACE: OriginOptions = OriginOptions {
        ignore_whitespace: true,
    };
    const HEAD: &str = "1111111111111111111111111111111111111111";
    const MERGE_HEAD: &str = "2222222222222222222222222222222222222222";

    fn start(commit: &str, text: &str) -> Version {
        Version::Start(HistoryStart {
            commit: Oid::from_str(commit).unwrap(),
            path: "f".to_owned(),
            text: text.as_bytes().to_vec(),
        })
    }

    fn head(text: &str) -> Version {
        start(HEAD, text)
    }

    fn merge_head(text: &str) -> Version {
        start(MERGE_HEAD, text)
    }

    fn uncommitted(change: UncommittedChange, text: &str, below: Vec<Version>) -> Version {
        Version::Uncommitted(UncommittedVersion {
            text: text.as_bytes().to_vec(),
            change,
            below,
        })
    }

    fn index(text: &str, below: Vec<Version>) -> Version {
        uncommitted(UncommittedChange::Staged, text, below)
    }

    fn working_tree(text: &str, below: Vec<Version>) -> Version {
        uncommitted(UncommittedChange::Unstaged, text, below)
    }

    type Step = (UncommittedChange, bool, Vec<(Vec<String>, Vec<String>)>);

    fn steps(press: &Press) -> Vec<Step> {
        press
            .steps
            .iter()
            .map(|step| {
                let hunks = step
                    .hunks
                    .iter()
                    .map(|hunk| (hunk.removed.clone(), hunk.added.clone()))
                    .collect();
                (step.change, step.wrote_shown, hunks)
            })
            .collect()
    }

    fn starts(press: &Press) -> Vec<(String, Vec<RangeInclusive<u32>>)> {
        press
            .starts
            .iter()
            .map(|start| (start.commit.to_string(), start.lines.clone()))
            .collect()
    }

    fn hunk(removed: &[&str], added: &[&str]) -> (Vec<String>, Vec<String>) {
        let owned = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect();
        (owned(removed), owned(added))
    }

    /// The start at `commit` following each run of `lines`, first and last.
    fn at(commit: &str, lines: &[(u32, u32)]) -> (String, Vec<RangeInclusive<u32>>) {
        let ranges = lines.iter().map(|&(first, last)| first..=last).collect();
        (commit.to_owned(), ranges)
    }

    #[test]
    fn follows_a_commits_lines_from_that_commit() {
        let shown = head("a\nb\nc\n");

        let press = press(&shown, 2..=3, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(starts(&press), [at(HEAD, &[(2, 3)])]);
    }

    #[test]
    fn lists_the_change_that_typed_a_line_and_offers_the_file_below() {
        let shown = working_tree("a\nnew\nb\n", vec![index("a\nb\n", vec![head("a\nb\n")])]);

        let press = press(&shown, 2..=2, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [(UncommittedChange::Unstaged, true, vec![hunk(&[], &["new"])])]
        );
        assert_eq!(starts(&press), [at(HEAD, &[])]);
    }

    #[test]
    fn lists_a_staged_line_the_working_tree_keeps_as_shown_text() {
        let shown = working_tree(
            "a\nnew\nb\n",
            vec![index("a\nnew\nb\n", vec![head("a\nb\n")])],
        );

        let press = press(&shown, 2..=2, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [(UncommittedChange::Staged, true, vec![hunk(&[], &["new"])])]
        );
        assert_eq!(starts(&press), [at(HEAD, &[])]);
    }

    #[test]
    fn lists_both_changes_of_a_line_changed_and_changed_back() {
        let shown = working_tree("a\n", vec![index("A\n", vec![head("a\n")])]);

        let press = press(&shown, 1..=1, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [
                (
                    UncommittedChange::Unstaged,
                    true,
                    vec![hunk(&["A"], &["a"])]
                ),
                (UncommittedChange::Staged, false, vec![hunk(&["a"], &["A"])]),
            ]
        );
        assert_eq!(starts(&press), [at(HEAD, &[(1, 1)])]);
    }

    #[test]
    fn lists_both_changes_of_a_line_removed_and_typed_back() {
        let shown = working_tree(
            "one\na\nthree\n",
            vec![index("one\nthree\n", vec![head("one\na\nthree\n")])],
        );

        let press = press(&shown, 2..=2, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [
                (UncommittedChange::Unstaged, true, vec![hunk(&[], &["a"])]),
                (UncommittedChange::Staged, false, vec![hunk(&["a"], &[])]),
            ]
        );
        assert_eq!(starts(&press), [at(HEAD, &[(2, 2)])]);
    }

    #[test]
    fn lists_a_deletion_inside_the_selection_and_follows_the_deleted_line() {
        let committed = "1\n2\n3\n4\n5\n";
        let shown = working_tree(
            "1\n2\n4\n5\n",
            vec![index(committed, vec![head(committed)])],
        );

        let press = press(&shown, 2..=3, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [(UncommittedChange::Unstaged, false, vec![hunk(&["3"], &[])])]
        );
        assert_eq!(starts(&press), [at(HEAD, &[(2, 4)])]);
    }

    #[test]
    fn lists_no_deletion_just_outside_the_selection() {
        let committed = "1\n2\n3\n4\n5\n";
        let shown = working_tree(
            "1\n2\n4\n5\n",
            vec![index(committed, vec![head(committed)])],
        );

        let press = press(&shown, 3..=4, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(starts(&press), [at(HEAD, &[(4, 5)])]);
    }

    #[test]
    fn lists_no_deletion_just_after_the_selection() {
        let committed = "1\n2\n3\n4\n5\n";
        let shown = working_tree(
            "1\n2\n3\n5\n",
            vec![index(committed, vec![head(committed)])],
        );

        let press = press(&shown, 1..=2, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(starts(&press), [at(HEAD, &[(1, 2)])]);
    }

    #[test]
    fn lists_a_staged_block_a_line_was_typed_just_above() {
        let shown = working_tree(
            "a\nX\nB\nc\n",
            vec![index("a\nB\nc\n", vec![head("a\nc\n")])],
        );

        let press = press(&shown, 2..=2, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [
                (UncommittedChange::Unstaged, true, vec![hunk(&[], &["X"])]),
                (UncommittedChange::Staged, false, vec![hunk(&[], &["B"])]),
            ]
        );
    }

    #[test]
    fn lists_a_staged_block_a_line_was_typed_just_below() {
        let shown = working_tree(
            "a\nB\nX\nc\n",
            vec![index("a\nB\nc\n", vec![head("a\nc\n")])],
        );

        let press = press(&shown, 3..=3, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [
                (UncommittedChange::Unstaged, true, vec![hunk(&[], &["X"])]),
                (UncommittedChange::Staged, false, vec![hunk(&[], &["B"])]),
            ]
        );
    }

    #[test]
    fn lists_no_staged_block_a_line_away_from_a_typed_line() {
        let shown = working_tree(
            "a\nB\nc\nX\n",
            vec![index("a\nB\nc\n", vec![head("a\nc\n")])],
        );

        let press = press(&shown, 4..=4, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [(UncommittedChange::Unstaged, true, vec![hunk(&[], &["X"])])]
        );
    }

    #[test]
    fn lists_only_the_label_of_a_change_with_nothing_below() {
        let shown = uncommitted(UncommittedChange::Untracked, "a\nb\n", Vec::new());

        let press = press(&shown, 1..=2, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [(UncommittedChange::Untracked, true, Vec::new())]
        );
        assert_eq!(starts(&press), []);
    }

    #[test]
    fn carries_at_most_the_capped_lines_of_a_hunk_with_its_true_counts() {
        let typed: String = (0..=MAX_HUNK_LINES).map(|_| "x\n").collect();
        let shown = working_tree(&typed, vec![head("")]);

        let press = press(&shown, 1..=1, EXACT).unwrap();

        let hunk = &press.steps[0].hunks[0];
        assert_eq!(hunk.added.len(), MAX_HUNK_LINES);
        assert_eq!(hunk.new_lines as usize, MAX_HUNK_LINES + 1);
    }

    #[test]
    fn follows_a_reindented_line_to_its_commit_when_whitespace_is_ignored() {
        let shown = working_tree("    a\nb\n", vec![head("a\nb\n")]);

        let press = press(&shown, 1..=1, IGNORING_WHITESPACE).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(starts(&press), [at(HEAD, &[(1, 1)])]);
    }

    #[test]
    fn consecutive_lines_join_into_one_range() {
        let lines = BTreeSet::from([1, 2, 3, 7, 9, 10]);

        assert_eq!(ranges(&lines), [1..=3, 7..=7, 9..=10]);
    }

    #[test]
    fn too_many_ranges_join_into_one_span() {
        let max = u32::try_from(MAX_RANGES).unwrap();
        let lines: BTreeSet<u32> = (0..=max).map(|n| n * 2 + 1).collect();

        let joined: Vec<_> = std::iter::once(1..=max * 2 + 1).collect();
        assert_eq!(ranges(&lines), joined);
    }

    mod file_history_starts {
        use super::super::file_history_starts;
        use super::*;

        fn starts_of(version: &Version) -> Vec<String> {
            file_history_starts(version)
                .unwrap()
                .into_iter()
                .map(|(commit, _)| commit.to_string())
                .collect()
        }

        #[test]
        fn starts_from_a_shown_commit() {
            assert_eq!(starts_of(&head("a\n")), [HEAD]);
        }

        #[test]
        fn starts_only_from_the_commits_that_hold_a_line() {
            let merged = index("a\nb\n", vec![head("a\nb\n"), merge_head("x\n")]);

            assert_eq!(starts_of(&working_tree("a\nb\n", vec![merged])), [HEAD]);
        }

        #[test]
        fn starts_from_every_commit_below_a_file_no_commit_holds_a_line_of() {
            let merged = index("x\n", vec![head("a\n"), merge_head("b\n")]);

            assert_eq!(
                starts_of(&working_tree("y\n", vec![merged])),
                [HEAD, MERGE_HEAD]
            );
        }

        #[test]
        fn starts_from_nothing_below_an_untracked_file() {
            let shown = uncommitted(UncommittedChange::Untracked, "a\n", Vec::new());

            assert_eq!(starts_of(&shown), Vec::<String>::new());
        }
    }

    #[test]
    fn lists_at_most_the_capped_hunks_of_a_step_and_counts_them_all() {
        let old: Vec<String> = (0..300).map(|line| line.to_string()).collect();
        let new: Vec<String> = (0..300)
            .map(|line| {
                if line % 2 == 0 {
                    format!("changed {line}")
                } else {
                    line.to_string()
                }
            })
            .collect();
        let (old, new) = (old.join("\n") + "\n", new.join("\n") + "\n");
        let shown = working_tree(&new, vec![head(&old)]);

        let press = press(&shown, 1..=300, EXACT).unwrap();

        assert_eq!(press.steps[0].hunk_count, 150);
        assert_eq!(press.steps[0].hunks.len(), MAX_STEP_HUNKS);
        assert_eq!(press.steps[0].hunks[0].added, ["changed 0"]);
    }

    #[test]
    fn refuses_lines_that_are_no_range_of_the_version() {
        let shown = working_tree("a\nb\n", vec![head("a\n")]);

        for lines in [0..=1, RangeInclusive::new(2, 1), 1..=3] {
            let error = press(&shown, lines, EXACT).unwrap_err();
            assert_eq!(error.code, "invalid_range");
        }
    }

    #[test]
    fn passes_a_position_by_a_hunk_another_version_below_keeps_the_lines_of() {
        let stashed = uncommitted(
            UncommittedChange::Stashed,
            "a\nb\n",
            vec![head("a\nb\nGONE\n")],
        );
        let merged = index(
            "a\ntheirs\nb\n",
            vec![stashed, merge_head("a\ntheirs\nb\n")],
        );

        let press = press(&merged, 2..=3, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(
            starts(&press),
            [at(HEAD, &[(2, 2)]), at(MERGE_HEAD, &[(2, 2)])]
        );
    }

    #[test]
    fn passes_a_position_after_a_replacement_another_version_below_keeps_by_its_end() {
        let stashed = uncommitted(
            UncommittedChange::Stashed,
            "a\nOLD\nb\n",
            vec![head("a\nOLD\nGONE\nb\n")],
        );
        let merged = index(
            "a\ntheirs\nb\n",
            vec![stashed, merge_head("a\ntheirs\nb\n")],
        );

        let press = press(&merged, 2..=3, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [(
                UncommittedChange::Stashed,
                false,
                vec![hunk(&["GONE"], &[])]
            )]
        );
        assert_eq!(
            starts(&press),
            [at(HEAD, &[(3, 4)]), at(MERGE_HEAD, &[(2, 2)])]
        );
    }

    /// The walk's lookups, as one scan over every hunk, which is too slow for a
    /// large file but plainly right.
    mod scanned {
        use super::Hunk;

        pub fn adding(diff: &[Hunk], line: u32) -> Option<usize> {
            diff.iter().position(|hunk| {
                hunk.new_lines > 0
                    && hunk.new_start <= line
                    && line < hunk.new_start + hunk.new_lines
            })
        }

        pub fn touching(diff: &[Hunk], position: u32) -> Option<usize> {
            diff.iter().position(|hunk| {
                if hunk.new_lines == 0 {
                    position == hunk.new_start
                } else {
                    hunk.new_start - 1 <= position && position < hunk.new_start + hunk.new_lines
                }
            })
        }

        pub fn old_of(diff: &[Hunk], new: u32) -> u32 {
            let before = diff.iter().filter(|hunk| {
                if hunk.new_lines == 0 {
                    hunk.new_start < new
                } else {
                    hunk.new_start + hunk.new_lines <= new
                }
            });
            let (removed, added) = before.fold((0, 0), |(removed, added), hunk| {
                (removed + hunk.old_lines, added + hunk.new_lines)
            });
            new - added + removed
        }
    }

    #[test]
    fn finds_each_hunk_as_a_scan_over_every_hunk_does() {
        // Every text of up to five lines drawn from two, against every other.
        let texts: Vec<String> = (0..=5u32)
            .flat_map(|length| {
                (0..1u32 << length).map(move |bits| {
                    (0..length)
                        .map(|line| if bits >> line & 1 == 1 { "a\n" } else { "b\n" })
                        .collect()
                })
            })
            .collect();

        for old in &texts {
            for new in &texts {
                let found = hunks(old.as_bytes(), new.as_bytes(), EXACT).unwrap();
                let diff = Diff::new(found.clone());
                let lines = u32::try_from(new.lines().count()).unwrap();
                for at in 0..=lines + 1 {
                    let case = format!("{old:?} -> {new:?} at {at}");
                    assert_eq!(diff.adding(at), scanned::adding(&found, at), "{case}");
                    assert_eq!(diff.touching(at), scanned::touching(&found, at), "{case}");
                    if scanned::adding(&found, at).is_none() {
                        assert_eq!(diff.old_of(at), scanned::old_of(&found, at), "{case}");
                    }
                }
            }
        }
    }

    mod during_a_merge {
        use super::*;

        #[test]
        fn follows_a_merged_in_line_from_the_merged_commit_alone() {
            let merged = index(
                "a\ntheirs\nb\n",
                vec![head("a\nb\n"), merge_head("a\ntheirs\nb\n")],
            );
            let shown = working_tree("a\ntheirs\nb\n", vec![merged]);

            let press = press(&shown, 2..=2, EXACT).unwrap();

            assert_eq!(steps(&press), []);
            assert_eq!(starts(&press), [at(MERGE_HEAD, &[(2, 2)])]);
        }

        #[test]
        fn lists_no_hunk_for_a_selection_around_a_merged_in_line() {
            let merged = index(
                "a\ntheirs\nb\n",
                vec![head("a\nb\n"), merge_head("a\ntheirs\nb\n")],
            );
            let shown = working_tree("a\ntheirs\nb\n", vec![merged]);

            let press = press(&shown, 1..=3, EXACT).unwrap();

            assert_eq!(steps(&press), []);
            assert_eq!(
                starts(&press),
                [at(HEAD, &[(1, 2)]), at(MERGE_HEAD, &[(2, 2)])]
            );
        }

        #[test]
        fn follows_no_line_the_merged_commit_replaced_beside_the_selection() {
            let merged = index(
                "a\ntheirs\nc\n",
                vec![head("a\nb\nc\n"), merge_head("a\ntheirs\nc\n")],
            );
            let shown = working_tree("a\ntheirs\nc\n", vec![merged]);

            let press = press(&shown, 1..=2, EXACT).unwrap();

            assert_eq!(steps(&press), []);
            assert_eq!(
                starts(&press),
                [at(HEAD, &[(1, 1)]), at(MERGE_HEAD, &[(2, 2)])]
            );
        }

        #[test]
        fn lists_a_staged_deletion_of_a_line_both_sides_had() {
            let merged = index("a\nc\n", vec![head("a\nb\nc\n"), merge_head("a\nb\nc\n")]);
            let shown = working_tree("a\nc\n", vec![merged]);

            let press = press(&shown, 1..=2, EXACT).unwrap();

            assert_eq!(
                steps(&press),
                [(UncommittedChange::Staged, false, vec![hunk(&["b"], &[])])]
            );
            assert_eq!(
                starts(&press),
                [at(HEAD, &[(1, 3)]), at(MERGE_HEAD, &[(2, 2)])]
            );
        }

        #[test]
        fn leaves_a_deletion_the_merged_commit_made_to_its_file_history() {
            let merged = index("a\nc\n", vec![head("a\nb\nc\n"), merge_head("a\nc\n")]);
            let shown = working_tree("a\nc\n", vec![merged]);

            let press = press(&shown, 1..=2, EXACT).unwrap();

            assert_eq!(steps(&press), []);
            assert_eq!(
                starts(&press),
                [at(HEAD, &[(1, 1), (3, 3)]), at(MERGE_HEAD, &[])]
            );
        }

        #[test]
        fn lists_no_hunk_between_lines_each_side_brought() {
            let merged = index(
                "a\ntheirs\nb\n",
                vec![head("a\nb\n"), merge_head("a\ntheirs\n")],
            );
            let shown = working_tree("a\ntheirs\nb\n", vec![merged]);

            let press = press(&shown, 1..=3, EXACT).unwrap();

            assert_eq!(steps(&press), []);
            assert_eq!(
                starts(&press),
                [at(HEAD, &[(1, 2)]), at(MERGE_HEAD, &[(2, 2)])]
            );
        }

        #[test]
        fn follows_a_resolved_line_from_each_side_it_replaced() {
            // The merged commit's diff has a hunk of its own before the resolution,
            // which the staged view does not draw.
            let merged = index(
                "a\nb\nresolved\n",
                vec![head("a\nb\nours\n"), merge_head("A\nb\ntheirs\n")],
            );
            let shown = working_tree("a\nb\nresolved\n", vec![merged]);

            let press = press(&shown, 3..=3, EXACT).unwrap();

            assert_eq!(
                steps(&press),
                [(
                    UncommittedChange::Staged,
                    true,
                    vec![hunk(&["ours"], &["resolved"])]
                )]
            );
            assert_eq!(
                starts(&press),
                [at(HEAD, &[(3, 3)]), at(MERGE_HEAD, &[(3, 3)])]
            );
        }
    }
}
