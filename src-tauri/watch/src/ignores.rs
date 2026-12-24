//! Which worktree paths git ignores, so that build output and the like refresh nothing.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use git2::{ErrorCode, Index, Repository};

use crate::roots::root_forms;

/// Answers whether git ignores a path of one worktree.
///
/// It keeps the index between batches, because parsing it is what an answer costs. Each
/// batch opens the repository afresh, so the config and the ignore files read as they are
/// now, and libgit2 parses the kept index again only when its file changed, the case
/// setting it was parsed under changed, or its file is gone.
pub(crate) struct Ignores {
    worktree: PathBuf,
    forms: Vec<PathBuf>,
    kept: Option<KeptIndex>,
}

struct KeptIndex {
    index: Index,
    ignore_case: bool,
}

/// One batch's answers: the repository and its index as they are on disk now.
pub(crate) struct IgnoreView<'a> {
    repo: Repository,
    index: &'a Index,
    forms: &'a [PathBuf],
}

impl Ignores {
    /// Answers for the worktree at `worktree`, about paths under any form of it a reported
    /// event may carry.
    #[must_use]
    pub(crate) fn of(worktree: &Path) -> Self {
        Self {
            worktree: worktree.to_owned(),
            forms: root_forms(worktree),
            kept: None,
        }
    }

    /// This batch's answers.
    ///
    /// # Errors
    ///
    /// Returns libgit2's error when the repository, its configuration or its index will
    /// not read. No answer is known then, so a caller takes the batch whole.
    pub(crate) fn view(&mut self) -> Result<IgnoreView<'_>, git2::Error> {
        let repo = Repository::open(&self.worktree)?;
        let ignore_case = match ignore_case(&repo) {
            Ok(ignore_case) => ignore_case,
            Err(error) if error.code() == ErrorCode::NotFound => false,
            Err(error) => return Err(error),
        };
        let reusable = self.kept.take().filter(|kept| {
            kept.ignore_case == ignore_case && kept.index.path().is_some_and(Path::exists)
        });
        let mut kept = match reusable {
            Some(kept) => kept,
            None => KeptIndex {
                index: repo.index()?,
                ignore_case,
            },
        };

        kept.index.read(false)?;
        let kept = self.kept.insert(kept);
        Ok(IgnoreView {
            repo,
            index: &kept.index,
            forms: &self.forms,
        })
    }
}

/// Whether `repo` is set to compare paths without regard to case.
fn ignore_case(repo: &Repository) -> Result<bool, git2::Error> {
    repo.config()?.get_bool("core.ignoreCase")
}

impl IgnoreView<'_> {
    /// Whether git ignores `path`. A path outside the worktree is not ignored.
    #[must_use]
    pub(crate) fn ignores(&self, path: &Path) -> bool {
        let Some(relative) = self
            .forms
            .iter()
            .find_map(|form| path.strip_prefix(form).ok())
        else {
            return false;
        };
        if is_never_ignored(relative)
            || self.tracks(relative)
            || self.tracks_something_under(relative)
            || self.is_inside_a_submodule(relative)
        {
            return false;
        }

        self.repo.is_path_ignored(relative).unwrap_or(false)
    }

    /// Whether the index holds `relative`, at any stage, a conflict's included.
    fn tracks(&self, relative: &Path) -> bool {
        (0..=3).any(|stage| self.index.get_path(relative, stage).is_some())
    }

    /// Whether `relative` is a directory the index holds a file under. Any answer but
    /// "nothing found" counts as yes, so a failed look refreshes rather than misses.
    fn tracks_something_under(&self, relative: &Path) -> bool {
        let mut prefix = relative.as_os_str().to_os_string();
        prefix.push("/");

        !matches!(
            self.index.find_prefix(prefix),
            Err(error) if error.code() == ErrorCode::NotFound
        )
    }

    /// Whether a directory above `relative` is a submodule, whose files the index keeps
    /// as one entry.
    fn is_inside_a_submodule(&self, relative: &Path) -> bool {
        const GITLINK: u32 = 0o160_000;

        relative
            .ancestors()
            .skip(1)
            .take_while(|parent| !parent.as_os_str().is_empty())
            .any(|parent| {
                (0..=3).any(|stage| {
                    self.index
                        .get_path(parent, stage)
                        .is_some_and(|entry| entry.mode == GITLINK)
                })
            })
    }
}

/// The worktree's root, its ignore files, its git directory, and any path that is not
/// plain names, which always count.
fn is_never_ignored(relative: &Path) -> bool {
    relative.as_os_str().is_empty()
        || relative.file_name() == Some(OsStr::new(".gitignore"))
        || relative.starts_with(".git")
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
}

#[cfg(test)]
mod tests;
