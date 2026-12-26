use super::lines::{self, Replaced};
use crate::comment_lines::CommentLines;
use crate::reviewdb::follows::{AnchoredThread, Landed, Lines, Move};
use git2::{Commit, Repository};
use trunk_git::commit;
use trunk_git::error::TrunkError;

pub(super) fn carry(
    repo: &Repository,
    commits: Replaced<'_, '_>,
    thread: AnchoredThread,
) -> Result<Move, TrunkError> {
    let to_oid = commits.replacement.id().into();
    let Some(lines) = &thread.lines else {
        return Ok(thread.moved_to(to_oid, None));
    };

    let basis = Basis::of(repo, commits.original, &thread, lines.span)?;
    let written = Lines {
        span: basis.span,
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

struct Basis<'r> {
    commit: Commit<'r>,
    span: CommentLines,
    changed_before: bool,
}

impl<'r> Basis<'r> {
    /// The commit the thread was written on. Where that one was collected, the
    /// commit it sits on now, keeping any change found before.
    fn of(
        repo: &'r Repository,
        left: &Commit<'r>,
        thread: &AnchoredThread,
        span: CommentLines,
    ) -> Result<Self, TrunkError> {
        let Some(written_on) = &thread.written_on else {
            return Ok(Self {
                commit: left.clone(),
                span,
                changed_before: false,
            });
        };

        let original = commit::find(repo, written_on.oid.oid())?;

        Ok(original.map_or_else(
            || Self {
                commit: left.clone(),
                span,
                changed_before: thread.code_changed,
            },
            |commit| Self {
                commit,
                span: written_on.span.unwrap_or(span),
                changed_before: false,
            },
        ))
    }
}
