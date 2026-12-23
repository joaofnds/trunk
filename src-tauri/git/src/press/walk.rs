//! The walk from a version of a file down through its uncommitted changes.

use super::indexed_diff::IndexedDiff;
use super::{Press, PressStart, PressStep};
use crate::error::TrunkError;
use crate::line_origin::{HistoryStart, Hunk, OriginOptions, UncommittedVersion, Version, hunks};
use git2::Oid;
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

/// What the walk carries into one version: lines, and positions, a position `p`
/// lying between line `p` and line `p + 1`.
#[derive(Debug, Clone, Default)]
pub(super) struct Carried {
    lines: BTreeSet<u32>,
    positions: BTreeSet<u32>,
}

impl Carried {
    /// The lines, and the position between each two of them, so a deletion inside
    /// the block is reached.
    pub(super) fn block(lines: RangeInclusive<u32>) -> Self {
        let positions = *lines.start()..*lines.end();

        Self {
            lines: lines.collect(),
            positions: positions.collect(),
        }
    }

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

        let removed = Self::block(hunk.old_start..=hunk.old_start + hunk.old_lines - 1);
        self.lines.extend(removed.lines);
        self.positions.extend(removed.positions);
    }
}

/// A start the walk reached, with the lines it was reached through.
struct Reached {
    commit: Oid,
    path: String,
    lines: BTreeSet<u32>,
}

pub(super) struct Walk {
    options: OriginOptions,
    steps: Vec<PressStep>,
    starts: Vec<Reached>,
}

impl Walk {
    pub(super) const fn new(options: OriginOptions) -> Self {
        Self {
            options,
            steps: Vec::new(),
            starts: Vec::new(),
        }
    }

    pub(super) fn press(self) -> Press {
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
    pub(super) fn visit(&mut self, version: &Version, carried: Carried) -> Result<(), TrunkError> {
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
    fn step(&mut self, version: &UncommittedVersion, carried: Carried) -> Result<(), TrunkError> {
        let mut below = version
            .below
            .iter()
            .map(|below| hunks(below.text(), &version.text, self.options).map(Below::new))
            .collect::<Result<Vec<_>, _>>()?;
        let wrote_a_line = carry_lines(&carried.lines, &mut below);
        let owns_a_position = carry_positions(&carried.positions, &mut below);
        if wrote_a_line || owns_a_position {
            self.steps.push(PressStep {
                change: version.change,
            });
        }

        for (version, below) in version.below.iter().zip(below) {
            let carried = below.carried();
            if !carried.is_empty() {
                self.visit(version, carried)?;
            }
        }

        Ok(())
    }
}

/// Carry each line below, and say whether the change wrote any.
fn carry_lines(lines: &BTreeSet<u32>, below: &mut [Below]) -> bool {
    let mut wrote = false;
    for &line in lines {
        if let Some(keeper) = below
            .iter_mut()
            .find(|below| below.diff.adding(line).is_none())
        {
            keeper.carried.line(keeper.diff.old_of(line));
            continue;
        }

        wrote = true;
        for below in &mut *below {
            below.replacing.extend(below.diff.adding(line));
        }
    }

    wrote
}

/// Carry each position below, and say whether the change owns a hunk at any.
fn carry_positions(positions: &BTreeSet<u32>, below: &mut [Below]) -> bool {
    let mut owns = false;
    for &position in positions {
        let owned = owns_hunk_at(below, position);
        owns |= owned;
        for below in &mut *below {
            match below.diff.touching(position) {
                Some(hunk) if owned => {
                    below.replacing.insert(hunk);
                }
                Some(hunk) => below
                    .carried
                    .position(beside(&below.diff.hunks[hunk], position)),
                None => below.carried.position(below.diff.old_of(position)),
            }
        }
    }

    owns
}

/// A version below the change, as the lines and positions reach it.
struct Below {
    diff: IndexedDiff,
    carried: Carried,
    /// Each hunk whose replaced lines go below, carried once however many lines it
    /// wrote, so a large hunk costs its size and not its size squared.
    replacing: BTreeSet<usize>,
}

impl Below {
    fn new(hunks: Vec<Hunk>) -> Self {
        Self {
            diff: IndexedDiff::new(hunks),
            carried: Carried::default(),
            replacing: BTreeSet::new(),
        }
    }

    fn carried(self) -> Carried {
        let mut carried = self.carried;
        for hunk in self.replacing {
            carried.replaced_by(&self.diff.hunks[hunk]);
        }

        carried
    }
}

/// Whether the hunk at `position` is the change's own: every version below has a hunk
/// there, and none keeps the lines the first one's adds. Otherwise a merged-in commit
/// made the change, and the step lists nothing.
fn owns_hunk_at(below: &[Below], position: u32) -> bool {
    let Some((first, others)) = below.split_first() else {
        return false;
    };
    let Some(hunk) = first.diff.touching(position) else {
        return false;
    };
    if others
        .iter()
        .any(|below| below.diff.touching(position).is_none())
    {
        return false;
    }

    let added = &first.diff.hunks[hunk];
    let mut added_lines = added.new_start..added.new_start + added.new_lines;
    !added_lines.any(|line| others.iter().any(|below| below.diff.adding(line).is_none()))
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
