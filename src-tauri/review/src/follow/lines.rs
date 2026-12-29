use crate::anchor::Side;
use crate::comment_lines::CommentLines;
use crate::reviewdb::follows::{Landed, Lines};
use crate::target::Scope;
use git2::{Commit, Repository, Tree};
use std::ops::Range;
use std::path::Path;
use trunk_git::changed_run::ChangedRun;
use trunk_git::error::TrunkError;
use trunk_git::line_span::LineSpan;
use trunk_git::tree_entry;

#[derive(Clone, Copy)]
pub(super) struct Replaced<'a, 'r> {
    pub(super) original: &'a Commit<'r>,
    pub(super) replacement: &'a Commit<'r>,
}

pub(super) fn carry(
    repo: &Repository,
    commits: Replaced<'_, '_>,
    lines: &Lines,
) -> Result<Landed, TrunkError> {
    let before = side_tree(commits.original, &lines.side)?;
    let after = side_tree(commits.replacement, &lines.side)?;
    let path = Path::new(&lines.file_path);

    let Some(after_blob) = blob_at(repo, after.as_ref(), path)? else {
        return Ok(Landed {
            span: lines.span,
            changed: true,
        });
    };

    if lines.scope == Scope::WholeFile {
        let before_blob = blob_at(repo, before.as_ref(), path)?.map(|blob| blob.id());

        return Ok(Landed {
            span: lines.span,
            changed: before_blob != Some(after_blob.id()),
        });
    }

    let Some(range) = lines.span.run() else {
        return Ok(Landed {
            span: lines.span,
            changed: false,
        });
    };

    let runs = match changes(repo, before.as_ref(), after.as_ref(), &lines.file_path)? {
        Changes::Lines(runs) => runs,
        Changes::Binary => {
            return Ok(Landed {
                span: lines.span,
                changed: true,
            });
        }
    };

    let landed = map_range(&runs, range, line_count(after_blob.content()))?;

    Ok(Landed {
        span: landed.into(),
        changed: runs.iter().any(|run| overlaps(&run.old_lines, range)),
    })
}

/// Whether `span`, on the side of the file `lines` are on, holds a line the commit changed.
pub(super) fn are_changed_by(
    repo: &Repository,
    commit: &Commit<'_>,
    lines: &Lines,
    span: CommentLines,
) -> Result<bool, TrunkError> {
    let base = first_parent_tree(commit)?;
    let changes = changes(repo, base.as_ref(), Some(&commit.tree()?), &lines.file_path)?;
    let (Some(range), Changes::Lines(runs)) = (span.run(), changes) else {
        return Ok(true);
    };

    Ok(runs.iter().any(|run| {
        let on_their_side = match lines.side {
            Side::New => &run.new_lines,
            Side::Old => &run.old_lines,
        };

        overlaps(on_their_side, range)
    }))
}

fn side_tree<'r>(commit: &Commit<'r>, side: &Side) -> Result<Option<Tree<'r>>, TrunkError> {
    match side {
        Side::New => Ok(Some(commit.tree()?)),
        Side::Old => first_parent_tree(commit),
    }
}

pub(super) fn first_parent_tree<'r>(commit: &Commit<'r>) -> Result<Option<Tree<'r>>, TrunkError> {
    if commit.parent_count() == 0 {
        return Ok(None);
    }

    Ok(Some(commit.parent(0)?.tree()?))
}

/// None for a submodule too, whose commit the repository need not hold.
fn blob_at<'r>(
    repo: &'r Repository,
    tree: Option<&Tree<'r>>,
    path: &Path,
) -> Result<Option<git2::Blob<'r>>, TrunkError> {
    let Some(tree) = tree else {
        return Ok(None);
    };

    match tree_entry::at(tree, path)? {
        Some(entry) if entry.kind() == Some(git2::ObjectType::Blob) => {
            Ok(Some(repo.find_blob(entry.id())?))
        }
        _ => Ok(None),
    }
}

/// How a file differs between two trees. Git gives no lines for a file it reads as binary,
/// which says nothing about whether any line kept its place.
enum Changes {
    Lines(Vec<ChangedRun>),
    Binary,
}

fn changes(
    repo: &Repository,
    before: Option<&Tree<'_>>,
    after: Option<&Tree<'_>>,
    file_path: &str,
) -> Result<Changes, TrunkError> {
    let mut options = git2::DiffOptions::new();
    options
        .pathspec(file_path)
        .disable_pathspec_match(true)
        .context_lines(0);
    let diff = repo.diff_tree_to_tree(before, after, Some(&mut options))?;
    let mut runs = Vec::new();

    for index in 0..diff.deltas().len() {
        let Some(patch) = git2::Patch::from_diff(&diff, index)? else {
            continue;
        };

        if patch.delta().flags().is_binary() {
            return Ok(Changes::Binary);
        }

        runs.extend(ChangedRun::all_in(&patch)?);
    }

    Ok(Changes::Lines(runs))
}

/// An insertion between two of the range's lines touches it, and one at either boundary
/// does not.
const fn overlaps(changed: &Range<u32>, range: LineSpan) -> bool {
    changed.start <= range.last() && changed.end > range.first()
}

fn map_range(runs: &[ChangedRun], range: LineSpan, length: u32) -> Result<LineSpan, TrunkError> {
    let start = map_line(runs, range.first(), End::Start).clamp(1, length.max(1));
    let end = map_line(runs, range.last(), End::End).clamp(start, length.max(start));

    LineSpan::try_from(start..=end)
}

#[derive(Clone, Copy)]
enum End {
    Start,
    End,
}

/// A line no run touches shifts by the lines the runs above it added. A line inside a run
/// lands on the matching end of the run's new lines, or, for a pure deletion, on the line
/// after the gap.
fn map_line(runs: &[ChangedRun], line: u32, end: End) -> u32 {
    let mut landed = line;
    for run in runs {
        if line < run.old_lines.start {
            break;
        }

        if line < run.old_lines.end {
            return match end {
                End::End if !run.new_lines.is_empty() => run.new_lines.end - 1,
                End::Start | End::End => run.new_lines.start,
            };
        }

        landed = run.new_lines.end + (line - run.old_lines.end);
    }

    landed
}

fn line_count(content: &[u8]) -> u32 {
    let text = String::from_utf8_lossy(content);

    u32::try_from(text.lines().count()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
