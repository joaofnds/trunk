//! Pairs the files a diff deleted with the files it added, so a moved file reads as one
//! rename wherever Trunk shows, counts or stages it.

mod in_parts;
mod unpaired;

use git2::{Diff, DiffFindOptions, DiffOptions, Index, Repository, Tree};

use crate::diff::{DiffRequestOptions, view_options};
use crate::error::TrunkError;
use in_parts::paired_in_parts;
use unpaired::Unpaired;

/// Up to this many, comparing each deleted file with each added one takes about 4 ms.
const FEW_COMPARISONS: usize = 10_000;

/// How alike, in percent, two files are when git calls one the other renamed.
const RENAMED: u16 = 50;

/// Git's own default for `diff.renameLimit`.
const RENAME_LIMIT: i32 = 1000;

/// What a diff compares.
#[derive(Clone, Copy)]
pub enum Sides<'a> {
    Trees {
        old: Option<&'a Tree<'a>>,
        new: Option<&'a Tree<'a>>,
    },
    Index {
        head: Option<&'a Tree<'a>>,
        index: &'a Index,
    },
}

/// The diff between `sides` under the view's options, each rename paired into one delta.
///
/// Its deltas are in no order a caller can rely on.
///
/// # Errors
///
/// Returns the git error when either side will not read or the diff will not build.
pub fn paired_diff<'r>(
    repo: &'r Repository,
    sides: Sides<'_>,
    view: &DiffRequestOptions,
) -> Result<Diff<'r>, TrunkError> {
    let source = Source { repo, sides, view };
    let mut whole = source.diff(&mut view_options(view))?;

    let unpaired = Unpaired::of(&whole);
    let comparisons = unpaired.comparisons();
    if comparisons <= FEW_COMPARISONS {
        pair(&mut whole, RENAMED)?;
        return Ok(whole);
    }

    match paired_in_parts(&source, whole, unpaired) {
        Ok(paired) => Ok(paired),
        Err(Stop::Git(error)) => Err(error.into()),
        Err(Stop::Overlapping) => {
            let mut whole = source.diff(&mut view_options(view))?;
            if comparisons <= most_comparisons(repo)? {
                pair(&mut whole, RENAMED)?;
            }
            Ok(whole)
        }
    }
}

/// Why a change was not paired in parts.
enum Stop {
    /// Git cannot tell one part's files from another's.
    Overlapping,
    Git(git2::Error),
}

impl From<git2::Error> for Stop {
    fn from(error: git2::Error) -> Self {
        Self::Git(error)
    }
}

/// How many comparisons git makes before it leaves the files unpaired.
fn most_comparisons(repo: &Repository) -> Result<usize, git2::Error> {
    let limit = repo
        .config()?
        .get_i32("diff.renameLimit")
        .unwrap_or(RENAME_LIMIT);

    Ok(usize::try_from(limit)
        .ok()
        .filter(|limit| *limit > 0)
        .map_or(usize::MAX, |limit| limit.saturating_mul(limit)))
}

/// Pairs each deleted file with the added one most like it, where the two are at least
/// `alike` percent the same.
fn pair(diff: &mut Diff<'_>, alike: u16) -> Result<(), git2::Error> {
    diff.find_similar(Some(
        DiffFindOptions::new()
            .renames(true)
            .rename_threshold(alike)
            .rename_limit(usize::MAX),
    ))
}

/// Pairs each deleted file with an added one holding the same contents.
fn pair_identical(diff: &mut Diff<'_>) -> Result<(), git2::Error> {
    diff.find_similar(Some(
        DiffFindOptions::new()
            .renames(true)
            .exact_match_only(true)
            .rename_limit(usize::MAX),
    ))
}

struct Source<'r, 's> {
    repo: &'r Repository,
    sides: Sides<'s>,
    view: &'s DiffRequestOptions,
}

impl<'r> Source<'r, '_> {
    fn diff(&self, options: &mut DiffOptions) -> Result<Diff<'r>, git2::Error> {
        match self.sides {
            Sides::Trees { old, new } => self.repo.diff_tree_to_tree(old, new, Some(options)),
            Sides::Index { head, index } => {
                self.repo
                    .diff_tree_to_index(head, Some(index), Some(options))
            }
        }
    }

    /// The diff of the files at `paths` alone. Git takes a path for the directory of that
    /// name too, so a deleted file cannot be told from the directory that replaced it.
    fn diff_of(&self, paths: &[&[u8]]) -> Result<Diff<'r>, Stop> {
        let mut options = view_options(self.view);
        options.disable_pathspec_match(true);
        for path in paths {
            options.pathspec(*path);
        }

        let diff = self.diff(&mut options)?;
        if diff.deltas().len() != paths.len() {
            return Err(Stop::Overlapping);
        }
        Ok(diff)
    }
}

#[cfg(test)]
mod tests;
