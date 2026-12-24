//! Carrying one thread onto the commit that replaced its own.

use super::lines::{self, Replaced};
use crate::reviewdb::follows::{AnchoredThread, Landed, LineRange, Lines, Move};
use git2::{Commit, Oid, Repository};
use trunk_git::commit;
use trunk_git::error::TrunkError;

/// The move that takes `thread` onto the replacement of its commit, deciding whether
/// its code changed against the commit it was written on.
pub(super) fn carry(
    repo: &Repository,
    commits: Replaced<'_, '_>,
    thread: AnchoredThread,
) -> Result<Move, TrunkError> {
    let to_oid = commits.replacement.id().to_string();
    let Some(lines) = &thread.lines else {
        return Ok(thread.moved_to(to_oid, None));
    };

    let basis = Basis::of(repo, commits.original, &thread, lines.range)?;
    let written = Lines {
        range: basis.range,
        ..lines.clone()
    };
    let carried = lines::carry(
        repo,
        Replaced {
            original: &basis.commit,
            ..commits
        },
        &written,
    )?;
    let landed = Landed {
        changed: carried.changed || basis.changed_before,
        ..carried
    };

    Ok(thread.moved_to(to_oid, Some(landed)))
}

/// What a thread's code is compared against, where its lines are numbered.
struct Basis<'r> {
    commit: Commit<'r>,
    range: LineRange,
    changed_before: bool,
}

impl<'r> Basis<'r> {
    /// The commit the thread was written on. Where that one was collected, the
    /// commit it sits on now, keeping any change found before.
    fn of(
        repo: &'r Repository,
        left: &Commit<'r>,
        thread: &AnchoredThread,
        range: LineRange,
    ) -> Result<Self, TrunkError> {
        let Some(written_on) = &thread.written_on else {
            return Ok(Self {
                commit: left.clone(),
                range,
                changed_before: false,
            });
        };

        let original = commit::find(repo, Oid::from_str(&written_on.oid)?)?;

        Ok(original.map_or_else(
            || Self {
                commit: left.clone(),
                range,
                changed_before: thread.code_changed,
            },
            |commit| Self {
                commit,
                range: written_on.range.unwrap_or(range),
                changed_before: false,
            },
        ))
    }
}
