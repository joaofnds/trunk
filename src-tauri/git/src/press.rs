//! What a press on shown lines reaches: the uncommitted changes that wrote or
//! replaced them, and the history starts their committed text stands on.

use std::collections::{BTreeSet, HashMap};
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

/// The most cells comparing one change may fill.
///
/// A cell is a pair of a character the change removed and one it wrote, counting
/// each line break between two lines as a character. Past it the trail follows a
/// line no further.
pub const MAX_TRAIL_CELLS: usize = 1_000_000;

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

    let mut walk = Walk::new(options, None);
    walk.visit(version, carried)?;
    Ok(walk.press())
}

/// The press on line `line` of `version`, with the trail of that line: the line as
/// each version the walk passes holds it, and what each change did to it.
///
/// # Errors
///
/// Returns `invalid_range` when `version` has no line `line`, and libgit2's error
/// when a diff cannot be computed.
pub fn press_with_trail(
    version: &Version,
    line: u32,
    options: OriginOptions,
) -> Result<(Press, Trail), TrunkError> {
    if line == 0 || line > version.line_count() {
        return Err(TrunkError::new(
            "invalid_range",
            format!(
                "Line {line} is no line of a file of {} lines.",
                version.line_count()
            ),
        ));
    }
    let mut trail = TrailRecorder::default();
    trail.line(version, line);
    let mut carried = Carried::default();
    carried.line(line);

    let mut walk = Walk::new(options, Some(trail));
    walk.visit(version, carried)?;
    let trail = walk
        .trail
        .take()
        .map(|trail| trail.trail)
        .unwrap_or_default();
    Ok((walk.press(), trail))
}

/// A line as the versions the walk passed hold it.
///
/// The trail runs from the version a view drew down to the history starts. Each
/// version, line and hunk is held once, and they refer to each other by their place
/// in [`Trail::versions`], [`Trail::lines`] and [`Trail::hunks`], the pressed line
/// first among the lines.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Trail {
    pub versions: Vec<TrailVersion>,
    pub lines: Vec<TrailLine>,
    pub hunks: Vec<TrailHunk>,
}

/// A version the trail passed: one an uncommitted change made, or a history start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrailVersion {
    Change {
        change: UncommittedChange,
    },
    Start {
        #[serde(serialize_with = "full_id")]
        commit: Oid,
        path: String,
    },
}

/// A line of a version, with what the change that made the version did to it.
///
/// The version is its place in [`Trail::versions`]. A line with no fate is one a
/// change wrote beside a line the trail follows, which the trail quotes without
/// following.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrailLine {
    pub version: usize,
    pub line: u32,
    /// The line's text, or `None` where it is past [`MAX_TRAIL_CELLS`], which the
    /// trail does not send. Such a line keeps a fate only where no comparison needs
    /// its text: at a start, kept as a line that reads the same, or written with
    /// nothing below.
    pub text: Option<String>,
    pub fate: Option<TrailFate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrailFate {
    /// The line stands at a history start, where the commits take over.
    AtStart,
    /// The change kept the line, which stands below as the line at `below`. Its
    /// text there differs where the diffs ignore whitespace.
    Kept { below: usize },
    /// The change wrote the line, replacing a hunk of each version below, in order.
    /// A version with nothing below gives none, so the change wrote all of it.
    Replaced { by: Vec<TrailReplaced> },
    /// Comparing the line with what stood below is past [`MAX_TRAIL_CELLS`]: a hunk
    /// that wrote it, or the line kept with text that differs below where either
    /// side is too long to send.
    TooLarge,
}

/// A hunk that wrote a line, by its place in [`Trail::hunks`], and where among the
/// hunk's added lines the line sits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrailReplaced {
    pub hunk: usize,
    pub at: usize,
}

/// The hunk of one version below that a change replaced to write lines.
///
/// It holds the version below, by its place in [`Trail::versions`], and the lines
/// removed from it and the lines written, by their place in [`Trail::lines`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrailHunk {
    pub below: usize,
    pub removed: Vec<usize>,
    pub added: Vec<usize>,
}

/// A hunk of the diff from one version to another, by the two versions' addresses
/// and the hunk's numbers.
type HunkKey = (*const Version, *const Version, [u32; 4]);

/// Records the trail as the walk decides each line's fate, so the trail and the
/// press follow one rule.
#[derive(Default)]
struct TrailRecorder {
    trail: Trail,
    /// Each version's place, by its address, which holds still while the walk
    /// borrows the versions. A version enters when the trail records a line of it.
    places: HashMap<*const Version, usize>,
    /// Each line held, by its version's place and its number.
    held: HashMap<(usize, u32), usize>,
    /// Where each line of each version starts, by the version's address, read once
    /// per version.
    line_starts: HashMap<*const Version, Vec<usize>>,
    /// Whether each hunk compared is within the bound, counted once per hunk.
    within: HashMap<HunkKey, bool>,
    /// Each hunk held, by its place in [`Trail::hunks`].
    hunks: HashMap<HunkKey, usize>,
}

impl TrailRecorder {
    /// The place of `version`, entered the first time the trail records in it.
    fn place(&mut self, version: &Version) -> usize {
        if let Some(&place) = self.places.get(&std::ptr::from_ref(version)) {
            return place;
        }
        self.trail.versions.push(match version {
            Version::Start(start) => TrailVersion::Start {
                commit: start.commit,
                path: start.path.clone(),
            },
            Version::Uncommitted(version) => TrailVersion::Change {
                change: version.change,
            },
        });
        let place = self.trail.versions.len() - 1;
        self.places.insert(std::ptr::from_ref(version), place);
        place
    }

    /// The place of line `line` of `version`.
    fn line(&mut self, version: &Version, line: u32) -> usize {
        let place = self.place(version);
        if let Some(&held) = self.held.get(&(place, line)) {
            return held;
        }
        let read = self.text_of(version, line);

        let at = self.trail.lines.len();
        self.trail.lines.push(TrailLine {
            version: place,
            line,
            text: (!past_the_bound(&read)).then_some(read),
            fate: None,
        });
        self.held.insert((place, line), at);
        at
    }

    /// The place of line `line` of `version`, where the trail follows it there: it
    /// holds the line and has not yet decided its fate. A line below a line the trail
    /// stopped at is one the walk carries and the trail does not.
    fn followed(&self, version: &Version, line: u32) -> Option<usize> {
        let place = *self.places.get(&std::ptr::from_ref(version))?;
        let held = *self.held.get(&(place, line))?;
        self.trail.lines[held].fate.is_none().then_some(held)
    }

    /// Records that the change kept the line at `held`, line `line` of `version`, as
    /// line `old` of `below`. A line past the bound on either side goes on only
    /// where it reads the same below, which needs no comparison.
    fn keep(&mut self, held: usize, version: &Version, line: u32, below: &Version, old: u32) {
        let kept_text = self.text_of(below, old);
        let omitted = self.trail.lines[held].text.is_none() || past_the_bound(&kept_text);
        if omitted && self.text_of(version, line) != kept_text {
            self.decide(held, TrailFate::TooLarge);
            return;
        }
        let kept = self.line(below, old);
        self.decide(held, TrailFate::Kept { below: kept });
    }

    /// Records that the change wrote the line at `held`, line `line` of `version`,
    /// replacing one of `hunks` in each version below. Each hunk is checked against
    /// the bound before any is recorded, so nothing is recorded below a line the
    /// trail stops at. A hunk holds the line among its added lines, so a line past
    /// the bound stops the trail wherever there is a hunk to compare it through.
    fn replace(&mut self, held: usize, version: &Version, hunks: &[(&Version, &Hunk)], line: u32) {
        let within = hunks
            .iter()
            .all(|&(below, hunk)| self.within(below, version, hunk));
        if !within {
            self.decide(held, TrailFate::TooLarge);
            return;
        }
        let by = hunks
            .iter()
            .map(|&(below, hunk)| TrailReplaced {
                hunk: self.hunk(below, version, hunk),
                at: (line - hunk.new_first()) as usize,
            })
            .collect();
        self.decide(held, TrailFate::Replaced { by });
    }

    /// Line `line` of `version`.
    fn text_of(&mut self, version: &Version, line: u32) -> String {
        let text = version.text();
        let starts = self
            .line_starts
            .entry(std::ptr::from_ref(version))
            .or_insert_with(|| LineStarts::of(text).starts);
        line_text(&text[starts[line as usize - 1]..])
    }

    fn decide(&mut self, line: usize, fate: TrailFate) {
        self.trail.lines[line].fate = Some(fate);
    }

    const fn key(below: &Version, version: &Version, hunk: &Hunk) -> HunkKey {
        let numbers = [
            hunk.old_start,
            hunk.old_lines,
            hunk.new_start,
            hunk.new_lines,
        ];
        (
            std::ptr::from_ref(below),
            std::ptr::from_ref(version),
            numbers,
        )
    }

    /// Whether comparing `hunk` of the diff from `below` to `version` fills at most
    /// [`MAX_TRAIL_CELLS`].
    fn within(&mut self, below: &Version, version: &Version, hunk: &Hunk) -> bool {
        let key = Self::key(below, version, hunk);
        if let Some(&within) = self.within.get(&key) {
            return within;
        }
        let removed = self.units(below, hunk.old_first()..hunk.old_first() + hunk.old_lines);
        let added = self.units(version, hunk.new_first()..hunk.new_first() + hunk.new_lines);
        let within = (removed + 1).saturating_mul(added + 1) <= MAX_TRAIL_CELLS;
        self.within.insert(key, within);
        within
    }

    /// The place of `hunk` of the diff from `below` to `version`, with its lines.
    fn hunk(&mut self, below: &Version, version: &Version, hunk: &Hunk) -> usize {
        let key = Self::key(below, version, hunk);
        if let Some(&place) = self.hunks.get(&key) {
            return place;
        }
        let removed = (hunk.old_first()..hunk.old_first() + hunk.old_lines)
            .map(|old| self.line(below, old))
            .collect();
        let added = (hunk.new_first()..hunk.new_first() + hunk.new_lines)
            .map(|new| self.line(version, new))
            .collect();
        let below = self.place(below);
        self.trail.hunks.push(TrailHunk {
            below,
            removed,
            added,
        });
        let place = self.trail.hunks.len() - 1;
        self.hunks.insert(key, place);
        place
    }

    /// The characters of `lines` of `version`, with a break between each line and
    /// the next. It stops counting past [`MAX_TRAIL_CELLS`], which no hunk within the
    /// bound reaches, so a hunk of a rewritten file is not read whole.
    fn units(&mut self, version: &Version, lines: std::ops::Range<u32>) -> usize {
        let mut units = 0;
        for (index, line) in lines.enumerate() {
            if units > MAX_TRAIL_CELLS {
                break;
            }
            let break_before = usize::from(index > 0);
            units += break_before + code_units(&self.text_of(version, line));
        }
        units
    }
}

fn code_units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Whether `text` is longer than the trail sends a line, in the UTF-16 code units
/// the view counts it in.
fn past_the_bound(text: &str) -> bool {
    code_units(text) > MAX_TRAIL_CELLS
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
    trail: Option<TrailRecorder>,
}

impl Walk {
    const fn new(options: OriginOptions, trail: Option<TrailRecorder>) -> Self {
        Self {
            options,
            steps: Vec::new(),
            starts: Vec::new(),
            trail,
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
                self.reach(version, start, carried);
                Ok(())
            }
            Version::Uncommitted(uncommitted) => self.step(version, uncommitted, carried),
        }
    }

    /// A position ends at a start, which holds no change to follow it into. Each
    /// start sits below one version, so the walk reaches it once.
    fn reach(&mut self, version: &Version, start: &HistoryStart, carried: Carried) {
        if let Some(trail) = &mut self.trail {
            for &line in &carried.lines {
                if let Some(held) = trail.followed(version, line) {
                    trail.decide(held, TrailFate::AtStart);
                }
            }
        }
        self.starts.push(Reached {
            commit: start.commit,
            path: start.path.clone(),
            lines: carried.lines,
        });
    }

    /// Carries `carried` through `version`'s change into each version below.
    /// `made` is `version` as the chain holds it, which the trail knows it by.
    ///
    /// A line any version below keeps goes to the first that keeps it. Otherwise
    /// the change wrote it, and what it replaced is carried against each version
    /// below. A position goes on to each version below, from what a hunk replaced
    /// where it touches one the change owns. A hunk a merged-in commit made is that
    /// commit's to follow, so the position passes it by.
    fn step(
        &mut self,
        made: &Version,
        version: &UncommittedVersion,
        carried: Carried,
    ) -> Result<(), TrunkError> {
        let diffs = version
            .below
            .iter()
            .map(|below| hunks(below.text(), &version.text, self.options).map(Diff::new))
            .collect::<Result<Vec<_>, _>>()?;
        let mut below = vec![Carried::default(); diffs.len()];
        // Each hunk of each diff whose replaced lines go below, carried once however
        // many lines it wrote, so a large hunk costs its size and not its size squared.
        let mut replacing = vec![BTreeSet::new(); diffs.len()];
        let mut listed = BTreeSet::new();
        let mut wrote = false;

        for &line in &carried.lines {
            if let Some(keeper) = diffs.iter().position(|diff| diff.adding(line).is_none()) {
                let old = diffs[keeper].old_of(line);
                below[keeper].line(old);
                if let Some(trail) = &mut self.trail
                    && let Some(held) = trail.followed(made, line)
                {
                    trail.keep(held, made, line, &version.below[keeper], old);
                }
                continue;
            }
            wrote = true;
            let mut replaced = Vec::new();
            for (index, diff) in diffs.iter().enumerate() {
                let Some(hunk) = diff.adding(line) else {
                    continue;
                };
                if index == 0 {
                    listed.insert(hunk);
                }
                replacing[index].insert(hunk);
                replaced.push((&version.below[index], &diff.hunks[hunk]));
            }
            if let Some(trail) = &mut self.trail
                && let Some(held) = trail.followed(made, line)
            {
                trail.replace(held, made, &replaced, line);
            }
        }

        for &position in &carried.positions {
            let owned = owned_at(&diffs, position);
            if let Some(hunk) = owned {
                listed.insert(hunk);
            }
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

        if wrote || !listed.is_empty() {
            let old = version.below.first().map_or(&[][..], Version::text);
            self.steps.push(PressStep {
                change: version.change,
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

/// The first line of `text` as the views show it: the bytes up to its line break,
/// without a carriage return right before the break, read as UTF-8 with each
/// invalid sequence replaced.
#[must_use]
pub fn line_text(text: &[u8]) -> String {
    let line = text
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(text, |end| {
            text[..end].strip_suffix(b"\r").unwrap_or(&text[..end])
        });
    String::from_utf8_lossy(line).into_owned()
}

/// Line `line` of `text`, numbered from 1, by the rule of [`line_text`], or `None`
/// past the text's last line.
#[must_use]
pub fn line_at(text: &[u8], line: u32) -> Option<String> {
    let index = usize::try_from(line.checked_sub(1)?).ok()?;
    text.split_inclusive(|byte| *byte == b'\n')
        .nth(index)
        .map(line_text)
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
        (first..first + count)
            .take(MAX_HUNK_LINES)
            .map(|line| self.line(line))
            .collect()
    }

    /// Line `line`, numbered from 1, as [`line_text`] reads it.
    fn line(&self, line: u32) -> String {
        let start = self.starts[line as usize - 1];
        line_text(&self.text[start..])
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

    type Step = (UncommittedChange, Vec<(Vec<String>, Vec<String>)>);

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
                (step.change, hunks)
            })
            .collect()
    }

    fn starts(press: &Press) -> Vec<(String, Option<RangeInclusive<u32>>)> {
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
    fn at(
        commit: &str,
        lines: Option<RangeInclusive<u32>>,
    ) -> (String, Option<RangeInclusive<u32>>) {
        (commit.to_owned(), lines)
    }

    #[test]
    fn follows_a_commits_lines_from_that_commit() {
        let shown = head("a\nb\nc\n");

        let press = press(&shown, 2..=3, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(starts(&press), [at(HEAD, Some(2..=3))]);
    }

    #[test]
    fn lists_the_change_that_typed_a_line_and_offers_the_file_below() {
        let shown = working_tree("a\nnew\nb\n", vec![index("a\nb\n", vec![head("a\nb\n")])]);

        let press = press(&shown, 2..=2, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [(UncommittedChange::Unstaged, vec![hunk(&[], &["new"])])]
        );
        assert_eq!(starts(&press), [at(HEAD, None)]);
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
            [(UncommittedChange::Staged, vec![hunk(&[], &["new"])])]
        );
        assert_eq!(starts(&press), [at(HEAD, None)]);
    }

    #[test]
    fn lists_both_changes_of_a_line_changed_and_changed_back() {
        let shown = working_tree("a\n", vec![index("A\n", vec![head("a\n")])]);

        let press = press(&shown, 1..=1, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [
                (UncommittedChange::Unstaged, vec![hunk(&["A"], &["a"])]),
                (UncommittedChange::Staged, vec![hunk(&["a"], &["A"])]),
            ]
        );
        assert_eq!(starts(&press), [at(HEAD, Some(1..=1))]);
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
                (UncommittedChange::Unstaged, vec![hunk(&[], &["a"])]),
                (UncommittedChange::Staged, vec![hunk(&["a"], &[])]),
            ]
        );
        assert_eq!(starts(&press), [at(HEAD, Some(2..=2))]);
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
            [(UncommittedChange::Unstaged, vec![hunk(&["3"], &[])])]
        );
        assert_eq!(starts(&press), [at(HEAD, Some(2..=4))]);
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
        assert_eq!(starts(&press), [at(HEAD, Some(4..=5))]);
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
        assert_eq!(starts(&press), [at(HEAD, Some(1..=2))]);
    }

    #[test]
    fn follows_a_staged_deletion_between_the_lines_an_unstaged_hunk_replaced() {
        let committed = "1\n2\n3\n4\n5\n";
        let shown = working_tree(
            "1\nX\n5\n",
            vec![index("1\n2\n4\n5\n", vec![head(committed)])],
        );

        let press = press(&shown, 2..=2, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [
                (UncommittedChange::Unstaged, vec![hunk(&["2", "4"], &["X"])]),
                (UncommittedChange::Staged, vec![hunk(&["3"], &[])]),
            ]
        );
        assert_eq!(starts(&press), [at(HEAD, Some(2..=4))]);
    }

    #[test]
    fn lists_no_staged_deletion_just_after_the_lines_an_unstaged_hunk_replaced() {
        let committed = "1\n2\n3\n4\n5\n";
        let shown = working_tree(
            "1\nX\n5\n",
            vec![index("1\n2\n3\n5\n", vec![head(committed)])],
        );

        let press = press(&shown, 2..=2, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [(UncommittedChange::Unstaged, vec![hunk(&["2", "3"], &["X"])])]
        );
        assert_eq!(starts(&press), [at(HEAD, Some(2..=3))]);
    }

    #[test]
    fn lists_no_staged_deletion_just_before_the_lines_an_unstaged_hunk_replaced() {
        let committed = "1\n2\n3\n4\n5\n";
        let shown = working_tree(
            "1\nX\n5\n",
            vec![index("1\n3\n4\n5\n", vec![head(committed)])],
        );

        let press = press(&shown, 2..=2, EXACT).unwrap();

        assert_eq!(
            steps(&press),
            [(UncommittedChange::Unstaged, vec![hunk(&["3", "4"], &["X"])])]
        );
        assert_eq!(starts(&press), [at(HEAD, Some(3..=4))]);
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
                (UncommittedChange::Unstaged, vec![hunk(&[], &["X"])]),
                (UncommittedChange::Staged, vec![hunk(&[], &["B"])]),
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
                (UncommittedChange::Unstaged, vec![hunk(&[], &["X"])]),
                (UncommittedChange::Staged, vec![hunk(&[], &["B"])]),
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
            [(UncommittedChange::Unstaged, vec![hunk(&[], &["X"])])]
        );
    }

    #[test]
    fn lists_only_the_label_of_a_change_with_nothing_below() {
        let shown = uncommitted(UncommittedChange::Untracked, "a\nb\n", Vec::new());

        let press = press(&shown, 1..=2, EXACT).unwrap();

        assert_eq!(steps(&press), [(UncommittedChange::Untracked, Vec::new())]);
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
        assert_eq!(starts(&press), [at(HEAD, Some(1..=1))]);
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
            [at(HEAD, Some(2..=2)), at(MERGE_HEAD, Some(2..=2))]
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
            [(UncommittedChange::Stashed, vec![hunk(&["GONE"], &[])])]
        );
        assert_eq!(
            starts(&press),
            [at(HEAD, Some(3..=4)), at(MERGE_HEAD, Some(2..=2))]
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
            assert_eq!(starts(&press), [at(MERGE_HEAD, Some(2..=2))]);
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
                [at(HEAD, Some(1..=2)), at(MERGE_HEAD, Some(2..=2))]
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
                [at(HEAD, Some(1..=1)), at(MERGE_HEAD, Some(2..=2))]
            );
        }

        #[test]
        fn lists_a_staged_deletion_of_a_line_both_sides_had() {
            let merged = index("a\nc\n", vec![head("a\nb\nc\n"), merge_head("a\nb\nc\n")]);
            let shown = working_tree("a\nc\n", vec![merged]);

            let press = press(&shown, 1..=2, EXACT).unwrap();

            assert_eq!(
                steps(&press),
                [(UncommittedChange::Staged, vec![hunk(&["b"], &[])])]
            );
            assert_eq!(
                starts(&press),
                [at(HEAD, Some(1..=3)), at(MERGE_HEAD, Some(2..=2))]
            );
        }

        #[test]
        fn follows_one_block_over_a_line_the_merged_commit_deleted() {
            let merged = index("a\nc\n", vec![head("a\nb\nc\n"), merge_head("a\nc\n")]);
            let shown = working_tree("a\nc\n", vec![merged]);

            let press = press(&shown, 1..=2, EXACT).unwrap();

            assert_eq!(steps(&press), []);
            assert_eq!(
                starts(&press),
                [at(HEAD, Some(1..=3)), at(MERGE_HEAD, None)]
            );
        }

        #[test]
        fn follows_one_block_over_a_line_the_merged_commit_replaced() {
            let merged = index(
                "a\ntheirs\nc\n",
                vec![head("a\nb\nc\n"), merge_head("a\ntheirs\nc\n")],
            );
            let shown = working_tree("a\ntheirs\nc\n", vec![merged]);

            let press = press(&shown, 1..=3, EXACT).unwrap();

            assert_eq!(steps(&press), []);
            assert_eq!(
                starts(&press),
                [at(HEAD, Some(1..=3)), at(MERGE_HEAD, Some(2..=2))]
            );
        }

        #[test]
        fn follows_one_block_over_a_kept_line_between_merged_in_lines() {
            let merged = index(
                "a\nt1\nb\nt2\nc\n",
                vec![head("a\nb\nc\n"), merge_head("a\nt1\nb\nt2\nc\n")],
            );
            let shown = working_tree("a\nt1\nb\nt2\nc\n", vec![merged]);

            let press = press(&shown, 1..=5, EXACT).unwrap();

            assert_eq!(steps(&press), []);
            assert_eq!(
                starts(&press),
                [at(HEAD, Some(1..=3)), at(MERGE_HEAD, Some(2..=4))]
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
                [at(HEAD, Some(1..=2)), at(MERGE_HEAD, Some(2..=2))]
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
                    vec![hunk(&["ours"], &["resolved"])]
                )]
            );
            assert_eq!(
                starts(&press),
                [at(HEAD, Some(3..=3)), at(MERGE_HEAD, Some(3..=3))]
            );
        }
    }

    #[test]
    fn reads_a_line_by_the_rule_the_views_show_lines_by() {
        let text = b"one\r\ntwo\nthree\r";

        let lines: Vec<_> = (0..=4).map(|line| super::line_at(text, line)).collect();

        assert_eq!(
            lines,
            [
                None,
                Some("one".to_owned()),
                Some("two".to_owned()),
                Some("three\r".to_owned()),
                None
            ]
        );
    }

    mod trail {
        use super::{EXACT, IGNORING_WHITESPACE, head, index, merge_head};
        use super::{uncommitted, working_tree};
        use crate::line_origin::{UncommittedChange, Version};
        use crate::press::{
            MAX_TRAIL_CELLS, Press, Trail, TrailFate, TrailLine, TrailReplaced, TrailVersion,
            press_with_trail,
        };

        fn version_named(trail: &Trail, at: usize) -> String {
            match &trail.versions[at] {
                TrailVersion::Change { change } => format!("{change:?}"),
                TrailVersion::Start { commit, .. } => commit.to_string()[..4].to_owned(),
            }
        }

        fn line_named(trail: &Trail, at: usize) -> String {
            let line = &trail.lines[at];
            format!("{} {}", version_named(trail, line.version), line.line)
        }

        /// A line's text quoted, or `omitted` where the trail does not send it.
        fn text_named(line: &TrailLine) -> String {
            line.text
                .as_ref()
                .map_or_else(|| String::from("omitted"), |text| format!("{text:?}"))
        }

        fn names(trail: &Trail, lines: &[usize]) -> String {
            lines
                .iter()
                .map(|&line| line_named(trail, line))
                .collect::<Vec<_>>()
                .join(", ")
        }

        /// Each line the trail holds, as `<version> <line> <text> <fate>`, the
        /// pressed line first. Each line it follows to a start is one the press
        /// reached there, so the trail and the walk agree.
        fn trail_of(press: &Press, trail: &Trail) -> Vec<String> {
            trail
                .lines
                .iter()
                .enumerate()
                .map(|(at, line)| {
                    let fate = match &line.fate {
                        None => "quoted".to_owned(),
                        Some(TrailFate::AtStart) => {
                            let TrailVersion::Start { commit, path } =
                                &trail.versions[line.version]
                            else {
                                panic!("a line at a start is on a version that is no start");
                            };
                            assert!(press.starts.iter().any(|start| start.commit == *commit
                                && start.path == *path
                                && start.lines.iter().any(|run| run.contains(&line.line))));
                            "at start".to_owned()
                        }
                        Some(TrailFate::Kept { below }) => {
                            format!("kept as {}", line_named(trail, *below))
                        }
                        Some(TrailFate::Replaced { by }) => {
                            assert_listed(press, trail, line, by);
                            let by = by
                                .iter()
                                .map(|replaced| {
                                    let hunk = &trail.hunks[replaced.hunk];
                                    format!(
                                        "{}: [{}] by [{}] at {}",
                                        version_named(trail, hunk.below),
                                        names(trail, &hunk.removed),
                                        names(trail, &hunk.added),
                                        replaced.at
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("; ");
                            format!("replaced {by}")
                        }
                        Some(TrailFate::TooLarge) => "too large".to_owned(),
                    };
                    format!("{} {} {fate}", line_named(trail, at), text_named(line))
                })
                .collect()
        }

        /// The hunk of the first version below that replaced `line` is one the press
        /// lists for the change that made `line`'s version, so the trail and the walk
        /// agree.
        fn assert_listed(press: &Press, trail: &Trail, line: &TrailLine, by: &[TrailReplaced]) {
            let Some(first) = by.first() else {
                return;
            };
            let first = &trail.hunks[first.hunk];
            let TrailVersion::Change { change } = trail.versions[line.version] else {
                panic!("a replaced line is on a version that is no change");
            };
            let texts = |lines: &[usize]| -> Vec<String> {
                lines
                    .iter()
                    .map(|&at| {
                        trail.lines[at]
                            .text
                            .clone()
                            .expect("a line within the bound has its text")
                    })
                    .collect()
            };
            let step = press
                .steps
                .iter()
                .find(|step| step.change == change)
                .expect("the press lists the change that replaced the line");
            assert!(
                step.hunks
                    .iter()
                    .any(|hunk| hunk.removed == texts(&first.removed)
                        && hunk.added == texts(&first.added)),
                "the press lists no hunk of {change:?} like the trail's"
            );
        }

        fn traced(shown: &Version, line: u32) -> Vec<String> {
            let (press, trail) = press_with_trail(shown, line, EXACT).unwrap();
            trail_of(&press, &trail)
        }

        #[test]
        fn follows_a_line_an_unstaged_edit_wrote_over_a_staged_one_to_head() {
            let shown = working_tree("a\nB!\n", vec![index("a\nB\n", vec![head("a\nb\n")])]);

            assert_eq!(
                traced(&shown, 2),
                [
                    "Unstaged 2 \"B!\" replaced Staged: [Staged 2] by [Unstaged 2] at 0",
                    "Staged 2 \"B\" replaced 1111: [1111 2] by [Staged 2] at 0",
                    "1111 2 \"b\" at start",
                ]
            );
        }

        #[test]
        fn follows_a_line_each_change_kept_to_head() {
            let shown = working_tree("a\nb\n", vec![index("a\nb\n", vec![head("a\nb\n")])]);

            assert_eq!(
                traced(&shown, 2),
                [
                    "Unstaged 2 \"b\" kept as Staged 2",
                    "Staged 2 \"b\" kept as 1111 2",
                    "1111 2 \"b\" at start",
                ]
            );
        }

        #[test]
        fn follows_a_reindented_line_whitespace_is_ignored_for_with_its_text_below() {
            let shown = working_tree("  b\n", vec![head("b\n")]);

            let (press, trail) = press_with_trail(&shown, 1, IGNORING_WHITESPACE).unwrap();

            assert_eq!(
                trail_of(&press, &trail),
                ["Unstaged 1 \"  b\" kept as 1111 1", "1111 1 \"b\" at start"]
            );
        }

        #[test]
        fn follows_a_line_typed_where_none_stood_to_no_line_below() {
            let shown = working_tree("a\nnew\nb\n", vec![head("a\nb\n")]);

            assert_eq!(
                traced(&shown, 2),
                ["Unstaged 2 \"new\" replaced 1111: [] by [Unstaged 2] at 0"]
            );
        }

        #[test]
        fn holds_each_hunk_once_however_many_lines_it_wrote() {
            let shown = working_tree("X\n", vec![index("p\nq\n", vec![head("P\nQ\n")])]);

            let (_, trail) = press_with_trail(&shown, 1, EXACT).unwrap();

            assert_eq!(trail.hunks.len(), 2);
        }

        #[test]
        fn holds_each_line_once_however_many_lines_reach_it() {
            let shown = working_tree("X\n", vec![index("p\nq\n", vec![head("P\nQ\n")])]);

            assert_eq!(
                traced(&shown, 1),
                [
                    "Unstaged 1 \"X\" replaced Staged: [Staged 1, Staged 2] by [Unstaged 1] at 0",
                    "Staged 1 \"p\" replaced 1111: [1111 1, 1111 2] by [Staged 1, Staged 2] at 0",
                    "Staged 2 \"q\" replaced 1111: [1111 1, 1111 2] by [Staged 1, Staged 2] at 1",
                    "1111 1 \"P\" at start",
                    "1111 2 \"Q\" at start",
                ]
            );
        }

        #[test]
        fn quotes_the_other_lines_a_hunk_wrote_without_following_them() {
            let shown = working_tree("A\nB\n", vec![head("a\nb\n")]);

            assert_eq!(
                traced(&shown, 2),
                [
                    "Unstaged 2 \"B\" replaced 1111: [1111 1, 1111 2] by [Unstaged 1, Unstaged 2] at 1",
                    "1111 1 \"a\" at start",
                    "1111 2 \"b\" at start",
                    "Unstaged 1 \"A\" quoted",
                ]
            );
        }

        #[test]
        fn follows_a_line_of_a_file_with_nothing_below_to_the_change_that_wrote_it() {
            for change in [
                UncommittedChange::Untracked,
                UncommittedChange::KeptByReview,
            ] {
                let shown = uncommitted(change, "x\n", vec![]);

                assert_eq!(traced(&shown, 1), [format!("{change:?} 1 \"x\" replaced ")]);
            }
        }

        #[test]
        fn follows_a_stashed_line_to_its_base() {
            let shown = uncommitted(UncommittedChange::Stashed, "a\nB\n", vec![head("a\nb\n")]);

            assert_eq!(
                traced(&shown, 2),
                [
                    "Stashed 2 \"B\" replaced 1111: [1111 2] by [Stashed 2] at 0",
                    "1111 2 \"b\" at start",
                ]
            );
        }

        #[test]
        fn follows_a_resolved_line_into_each_side_it_replaced() {
            let shown = index(
                "a\nresolved\n",
                vec![head("a\nours\n"), merge_head("a\ntheirs\n")],
            );

            assert_eq!(
                traced(&shown, 2),
                [
                    "Staged 2 \"resolved\" replaced 1111: [1111 2] by [Staged 2] at 0; 2222: [2222 2] by [Staged 2] at 0",
                    "1111 2 \"ours\" at start",
                    "2222 2 \"theirs\" at start",
                ]
            );
        }

        #[test]
        fn follows_a_merged_in_line_into_the_side_that_keeps_it() {
            let shown = index(
                "a\ntheirs\n",
                vec![head("a\nours\n"), merge_head("a\ntheirs\n")],
            );

            assert_eq!(
                traced(&shown, 2),
                [
                    "Staged 2 \"theirs\" kept as 2222 2",
                    "2222 2 \"theirs\" at start",
                ]
            );
        }

        #[test]
        fn reads_a_line_without_the_carriage_return_git_stores_before_its_break() {
            let shown = working_tree("a\r\nB\r\n", vec![head("a\r\nb\r\n")]);

            assert_eq!(
                traced(&shown, 2),
                [
                    "Unstaged 2 \"B\" replaced 1111: [1111 2] by [Unstaged 2] at 0",
                    "1111 2 \"b\" at start",
                ]
            );
        }

        #[test]
        fn follows_no_further_a_change_too_large_to_compare() {
            let long = "x".repeat(MAX_TRAIL_CELLS / 2);
            let shown = working_tree(&format!("{long}\n"), vec![head("a\nb\n")]);

            assert_eq!(
                traced(&shown, 1),
                [format!("Unstaged 1 {long:?} too large")]
            );
        }

        #[test]
        fn follows_a_line_too_long_to_send_that_no_change_touched() {
            let long = "x".repeat(MAX_TRAIL_CELLS + 1);
            let text = format!("{long}\n");
            let shown = working_tree(&text, vec![head(&text)]);

            assert_eq!(
                traced(&shown, 1),
                [
                    "Unstaged 1 omitted kept as 1111 1",
                    "1111 1 omitted at start"
                ]
            );
        }

        #[test]
        fn follows_no_further_a_line_too_long_to_send_that_a_change_reindented() {
            let long = "x".repeat(MAX_TRAIL_CELLS + 1);
            let shown = working_tree(&format!("  {long}\n"), vec![head(&format!("{long}\n"))]);

            let (press, trail) = press_with_trail(&shown, 1, IGNORING_WHITESPACE).unwrap();

            assert_eq!(
                trail_of(&press, &trail),
                [String::from("Unstaged 1 omitted too large")]
            );
        }

        #[test]
        fn follows_no_further_a_line_a_change_kept_from_one_too_long_to_send() {
            let padded = format!("x{}", " ".repeat(MAX_TRAIL_CELLS));
            let shown = working_tree("x\n", vec![head(&format!("{padded}\n"))]);

            let (press, trail) = press_with_trail(&shown, 1, IGNORING_WHITESPACE).unwrap();

            assert_eq!(
                trail_of(&press, &trail),
                [String::from("Unstaged 1 \"x\" too large")]
            );
        }

        #[test]
        fn follows_no_further_a_line_too_long_to_send_that_a_change_kept_from_a_short_one() {
            let padded = format!("x{}", " ".repeat(MAX_TRAIL_CELLS));
            let shown = working_tree(&format!("{padded}\n"), vec![head("x\n")]);

            let (press, trail) = press_with_trail(&shown, 1, IGNORING_WHITESPACE).unwrap();

            assert_eq!(
                trail_of(&press, &trail),
                [String::from("Unstaged 1 omitted too large")]
            );
        }

        #[test]
        fn hands_a_line_too_long_to_send_at_a_history_start_to_the_commits() {
            let long = "x".repeat(MAX_TRAIL_CELLS + 1);
            let shown = head(&format!("{long}\n"));

            assert_eq!(traced(&shown, 1), [String::from("1111 1 omitted at start")]);
        }

        #[test]
        fn sends_a_line_too_long_to_send_with_null_text() {
            let long = "x".repeat(MAX_TRAIL_CELLS + 1);
            let shown = head(&format!("{long}\n"));

            let (_, trail) = press_with_trail(&shown, 1, EXACT).unwrap();

            assert_eq!(
                serde_json::to_value(&trail.lines[0]).unwrap(),
                serde_json::json!({
                    "version": 0,
                    "line": 1,
                    "text": null,
                    "fate": { "kind": "at_start" },
                })
            );
        }

        #[test]
        fn compares_a_change_just_within_the_bound() {
            // One removed character against the added line: (1 + 1) * (added + 1)
            // cells.
            let long = "x".repeat(MAX_TRAIL_CELLS / 2 - 1);
            let shown = working_tree(&format!("{long}\n"), vec![head("a\n")]);

            assert_eq!(
                traced(&shown, 1),
                [
                    format!("Unstaged 1 {long:?} replaced 1111: [1111 1] by [Unstaged 1] at 0"),
                    String::from("1111 1 \"a\" at start"),
                ]
            );
        }

        #[test]
        fn records_nothing_below_a_resolved_line_one_side_of_which_is_too_large() {
            let long = "x".repeat(MAX_TRAIL_CELLS);
            let shown = index(
                "a\nresolved\n",
                vec![head("a\nours\n"), merge_head(&format!("a\n{long}\n"))],
            );

            let (_, trail) = press_with_trail(&shown, 2, EXACT).unwrap();

            assert_eq!(trail_of_lines(&trail), ["Staged 2 \"resolved\" too large"]);
            assert_eq!(trail.versions.len(), 1);
        }

        /// Each line as [`trail_of`] names it, for a trail whose press is not checked.
        fn trail_of_lines(trail: &Trail) -> Vec<String> {
            trail
                .lines
                .iter()
                .enumerate()
                .map(|(at, line)| {
                    let fate = match line.fate {
                        Some(TrailFate::TooLarge) => "too large",
                        _ => "other",
                    };
                    format!("{} {} {fate}", line_named(trail, at), text_named(line))
                })
                .collect()
        }

        #[test]
        fn counts_a_line_in_utf16_code_units_against_the_bound() {
            // One character, two code units, four bytes.
            let long = "\u{1F600}".repeat(MAX_TRAIL_CELLS / 2 + 1);
            let shown = uncommitted(UncommittedChange::Untracked, &format!("{long}\n"), vec![]);

            assert_eq!(
                traced(&shown, 1),
                [String::from("Untracked 1 omitted replaced ")]
            );
        }

        #[test]
        fn keeps_a_line_exactly_as_long_as_the_bound() {
            // One code unit and two bytes each, so the bytes are past the bound.
            let long = "\u{e9}".repeat(MAX_TRAIL_CELLS);
            let shown = uncommitted(UncommittedChange::Untracked, &format!("{long}\n"), vec![]);

            assert_eq!(
                traced(&shown, 1),
                [format!("Untracked 1 {long:?} replaced ")]
            );
        }

        #[test]
        fn counts_a_cell_for_no_removed_character_against_the_bound() {
            // (0 + 1) * (added + 1) cells.
            let long = "x".repeat(MAX_TRAIL_CELLS);
            let shown = working_tree(&format!("{long}\na\n"), vec![head("a\n")]);

            assert_eq!(
                traced(&shown, 1),
                [format!("Unstaged 1 {long:?} too large")]
            );
        }

        #[test]
        fn counts_a_cell_for_no_added_character_against_the_bound() {
            // (removed + 1) * (0 + 1) cells.
            let long = "x".repeat(MAX_TRAIL_CELLS);
            let shown = working_tree("\n", vec![head(&format!("{long}\n"))]);

            assert_eq!(
                traced(&shown, 1),
                [String::from("Unstaged 1 \"\" too large")]
            );
        }

        #[test]
        fn counts_each_break_between_removed_lines_against_the_bound() {
            // (499,999 + 1 break + 0 + 1) * (1 + 1) cells, one break past the bound.
            let long = "x".repeat(MAX_TRAIL_CELLS / 2 - 1);
            let shown = working_tree("y\n", vec![head(&format!("{long}\n\n"))]);

            assert_eq!(
                traced(&shown, 1),
                [String::from("Unstaged 1 \"y\" too large")]
            );
        }

        #[test]
        fn traces_the_line_the_press_names_only() {
            let shown = working_tree("a\nb\n", vec![head("a\nb\n")]);

            let result = press_with_trail(&shown, 3, EXACT);

            assert_eq!(result.unwrap_err().code, "invalid_range");
        }
    }
}
