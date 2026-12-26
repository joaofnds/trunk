use super::indexed_diff::IndexedDiff;
use super::{Press, PressStart, PressStep};
use crate::changed_run::ChangedRun;
use crate::error::TrunkError;
use crate::history_start::HistoryStart;
use crate::line_origin::{OriginOptions, UncommittedVersion, Version, changed_runs};
use crate::line_span::LineSpan;
use std::collections::BTreeSet;
use std::ops::{Range, RangeInclusive};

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

    fn replaced_by(&mut self, run: &ChangedRun) {
        let Range { start, end } = run.old_lines;
        if run.old_lines.is_empty() {
            self.position(start - 1);
            return;
        }

        let removed = Self::block(start..=end - 1);
        self.lines.extend(removed.lines);
        self.positions.extend(removed.positions);
    }
}

struct Reached {
    start: HistoryStart,
    lines: BTreeSet<u32>,
}

impl Reached {
    fn press_start(self) -> Result<PressStart, TrunkError> {
        let lines = self
            .lines
            .first()
            .zip(self.lines.last())
            .map(|(&first, &last)| LineSpan::try_from(first..=last))
            .transpose()?;

        Ok(PressStart {
            start: self.start,
            lines,
        })
    }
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

    pub(super) fn press(self) -> Result<Press, TrunkError> {
        let starts = self
            .starts
            .into_iter()
            .map(Reached::press_start)
            .collect::<Result<_, _>>()?;

        Ok(Press {
            steps: self.steps,
            starts,
        })
    }

    pub(super) fn visit(&mut self, version: &Version, carried: Carried) -> Result<(), TrunkError> {
        match version {
            Version::Start(version) => {
                self.reach(&version.start, carried);
                Ok(())
            }
            Version::Uncommitted(uncommitted) => self.step(uncommitted, carried),
        }
    }

    /// A position ends at a start, which holds no change to follow it into. Each
    /// start sits below one version, so the walk reaches it once.
    fn reach(&mut self, start: &HistoryStart, carried: Carried) {
        self.starts.push(Reached {
            start: start.clone(),
            lines: carried.lines,
        });
    }

    /// Carries `carried` through `version`'s change into each version below.
    ///
    /// A line any version below keeps goes to the first that keeps it. Otherwise
    /// the change wrote it, and what it replaced is carried against each version
    /// below. A position goes on to each version below, from what a run replaced
    /// where it touches one the change owns. A run a merged-in commit made is that
    /// commit's to follow, so the position passes it by.
    fn step(&mut self, version: &UncommittedVersion, carried: Carried) -> Result<(), TrunkError> {
        let mut below = version
            .below
            .iter()
            .map(|below| changed_runs(below.text(), &version.text, self.options).map(Below::new))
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

fn carry_positions(positions: &BTreeSet<u32>, below: &mut [Below]) -> bool {
    let mut owns = false;
    for &position in positions {
        let owned = owns_run_at(below, position);
        owns |= owned;
        for below in &mut *below {
            match below.diff.touching(position) {
                Some(run) if owned => {
                    below.replacing.insert(run);
                }
                Some(run) => below
                    .carried
                    .position(beside(&below.diff.runs[run], position)),
                None => below.carried.position(below.diff.old_of(position)),
            }
        }
    }

    owns
}

struct Below {
    diff: IndexedDiff,
    carried: Carried,
    /// Each run whose replaced lines go below, carried once however many lines it
    /// wrote, so a large run costs its size and not its size squared.
    replacing: BTreeSet<usize>,
}

impl Below {
    fn new(runs: Vec<ChangedRun>) -> Self {
        Self {
            diff: IndexedDiff::new(runs),
            carried: Carried::default(),
            replacing: BTreeSet::new(),
        }
    }

    fn carried(self) -> Carried {
        let mut carried = self.carried;
        for run in self.replacing {
            carried.replaced_by(&self.diff.runs[run]);
        }

        carried
    }
}

/// Whether the run at `position` is the change's own: every version below has a run
/// there, and none keeps the lines the first one's adds. Otherwise a merged-in commit
/// made the change, and the step lists nothing.
fn owns_run_at(below: &[Below], position: u32) -> bool {
    let Some((first, others)) = below.split_first() else {
        return false;
    };

    let Some(run) = first.diff.touching(position) else {
        return false;
    };

    if others
        .iter()
        .any(|below| below.diff.touching(position).is_none())
    {
        return false;
    }

    let added = &first.diff.runs[run];
    !added
        .new_lines
        .clone()
        .any(|line| others.iter().any(|below| below.diff.adding(line).is_none()))
}

const fn beside(run: &ChangedRun, position: u32) -> u32 {
    if position < run.new_lines.start {
        run.old_lines.start - 1
    } else {
        run.old_lines.end - 1
    }
}
