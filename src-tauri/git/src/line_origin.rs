use crate::changed_run::ChangedRun;
use crate::diff::new_diff_options;
use crate::error::TrunkError;
use crate::history_start::HistoryStart;
use crate::widen;

mod refusal;
mod version;

pub(crate) use refusal::MAX_LINES;
pub(crate) use refusal::MAX_TEXT_BYTES;
pub use refusal::Refusal;
pub(crate) use version::{StartVersion, UncommittedVersion, line_count};
pub use version::{UncommittedChange, Version};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginOptions {
    pub ignore_whitespace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineOrigin {
    Held { start: HistoryStart, line: u32 },
    Written(UncommittedChange),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineOrigins {
    starts: Vec<HistoryStart>,
    lines: Vec<Origin>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Held { start: u32, line: u32 },
    Written(UncommittedChange),
}

impl LineOrigins {
    pub fn iter(&self) -> impl Iterator<Item = LineOrigin> + '_ {
        self.lines.iter().map(|origin| self.resolved(*origin))
    }

    fn resolved(&self, origin: Origin) -> LineOrigin {
        match origin {
            Origin::Held { start, line } => LineOrigin::Held {
                start: self.starts[widen::index(start)].clone(),
                line,
            },
            Origin::Written(change) => LineOrigin::Written(change),
        }
    }

    pub(crate) fn into_holding(self) -> Vec<HistoryStart> {
        let mut starts: Vec<Option<HistoryStart>> = self.starts.into_iter().map(Some).collect();

        let mut holding = Vec::new();
        for origin in self.lines {
            if let Origin::Held { start, .. } = origin
                && let Some(start) = starts[widen::index(start)].take()
            {
                holding.push(start);
            }
        }

        holding
    }
}

/// # Errors
///
/// Returns libgit2's error when a diff cannot be computed.
pub fn line_origins(version: &Version, options: OriginOptions) -> Result<LineOrigins, TrunkError> {
    match version {
        Version::Start(version) => Ok(LineOrigins {
            starts: vec![version.start.clone()],
            lines: (1..=line_count(&version.text))
                .map(|line| Origin::Held { start: 0, line })
                .collect(),
        }),
        Version::Uncommitted(version) => uncommitted_origins(version, options),
    }
}

fn uncommitted_origins(
    version: &UncommittedVersion,
    options: OriginOptions,
) -> Result<LineOrigins, TrunkError> {
    let mut starts = Vec::new();
    let mut lines: Vec<Option<Origin>> = vec![None; widen::index(line_count(&version.text))];

    for below in &version.below {
        let kept = kept_lines(below.text(), &version.text, options)?;
        let below_origins = line_origins(below, options)?;
        let shift = u32::try_from(starts.len()).unwrap_or(u32::MAX);
        starts.extend(below_origins.starts);
        for (origin, kept_as) in lines.iter_mut().zip(kept) {
            if let (None, Some(line)) = (&origin, kept_as) {
                *origin = Some(match below_origins.lines[widen::index(line) - 1] {
                    Origin::Held { start, line } => Origin::Held {
                        start: start + shift,
                        line,
                    },
                    written @ Origin::Written(_) => written,
                });
            }
        }
    }

    Ok(LineOrigins {
        starts,
        lines: lines
            .into_iter()
            .map(|origin| origin.unwrap_or(Origin::Written(version.change)))
            .collect(),
    })
}

pub(crate) fn changed_runs(
    old: &[u8],
    new: &[u8],
    options: OriginOptions,
) -> Result<Vec<ChangedRun>, git2::Error> {
    let mut diff_options = new_diff_options();
    diff_options.ignore_whitespace(options.ignore_whitespace);

    ChangedRun::between(old, new, diff_options)
}

fn kept_lines(
    old: &[u8],
    new: &[u8],
    options: OriginOptions,
) -> Result<Vec<Option<u32>>, TrunkError> {
    let runs = changed_runs(old, new, options)?;

    let new_count = line_count(new);
    let mut kept = Vec::with_capacity(widen::index(new_count));
    let mut old_line = 1;
    let mut new_line = 1;
    for run in &runs {
        while new_line < run.new_lines.start {
            kept.push(Some(old_line));
            old_line += 1;
            new_line += 1;
        }
        for _ in run.new_lines.clone() {
            kept.push(None);
            new_line += 1;
        }
        old_line = run.old_lines.end;
    }
    while new_line <= new_count {
        kept.push(Some(old_line));
        old_line += 1;
        new_line += 1;
    }

    Ok(kept)
}

#[cfg(test)]
mod tests;
