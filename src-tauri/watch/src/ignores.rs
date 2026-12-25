use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

use git2::{ErrorCode, Index, Repository};
use trunk_git::{file_mode, setting};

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

/// The answers for one batch. A burst such as an install changes thousands of files in
/// a few directories, so it remembers which directories git ignores whole.
pub(crate) struct IgnoreView<'a> {
    repo: Repository,
    index: &'a Index,
    forms: &'a [PathBuf],
    ignored_whole: HashMap<PathBuf, bool>,
}

impl Ignores {
    #[must_use]
    pub(crate) fn of(worktree: &Path) -> Self {
        Self {
            worktree: worktree.to_owned(),
            forms: root_forms(worktree),
            kept: None,
        }
    }

    pub(crate) fn view(&mut self) -> Result<IgnoreView<'_>, git2::Error> {
        let repo = Repository::open(&self.worktree)?;
        let ignore_case = setting::boolean(&repo.config()?, "core.ignorecase")?.unwrap_or(false);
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
            ignored_whole: HashMap::new(),
        })
    }
}

impl IgnoreView<'_> {
    #[must_use]
    pub(crate) fn ignores(&mut self, path: &Path) -> bool {
        let Some(relative) = self
            .forms
            .iter()
            .find_map(|form| path.strip_prefix(form).ok())
        else {
            return false;
        };

        if is_never_ignored(relative) {
            return false;
        }

        self.is_under_a_directory_ignored_whole(relative)
            || (!self.reaches_the_index(relative)
                && self.repo.is_path_ignored(relative).unwrap_or(false))
    }

    /// Git looks at no rule for a path inside an ignored directory, so such a directory
    /// answers for everything under it unless the index holds something there.
    fn is_under_a_directory_ignored_whole(&mut self, relative: &Path) -> bool {
        let Some(directory) = relative
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        else {
            return false;
        };

        if let Some(&known) = self.ignored_whole.get(directory) {
            return known;
        }

        let is_ignored_whole = self.is_under_a_directory_ignored_whole(directory)
            || (!self.reaches_the_index(directory)
                && self
                    .repo
                    .is_path_ignored(as_directory(directory))
                    .unwrap_or(false));
        self.ignored_whole
            .insert(directory.to_owned(), is_ignored_whole);

        is_ignored_whole
    }

    /// Whether the index holds `relative`, something under it, or the submodule it is in.
    fn reaches_the_index(&self, relative: &Path) -> bool {
        self.tracks(relative)
            || self.tracks_something_under(relative)
            || self.is_inside_a_submodule(relative)
    }

    /// Whether the index holds `relative`, at any stage, a conflict's included.
    fn tracks(&self, relative: &Path) -> bool {
        (0..=3).any(|stage| self.index.get_path(relative, stage).is_some())
    }

    /// Whether `relative` is a directory the index holds a file under. Any answer but
    /// "nothing found" counts as yes, so a failed look refreshes rather than misses.
    fn tracks_something_under(&self, relative: &Path) -> bool {
        !matches!(
            self.index.find_prefix(as_directory(relative)),
            Err(error) if error.code() == ErrorCode::NotFound
        )
    }

    fn is_inside_a_submodule(&self, relative: &Path) -> bool {
        relative
            .ancestors()
            .skip(1)
            .take_while(|parent| !parent.as_os_str().is_empty())
            .any(|parent| {
                (0..=3).any(|stage| {
                    self.index
                        .get_path(parent, stage)
                        .is_some_and(|entry| file_mode::is_submodule(entry.mode))
                })
            })
    }
}

/// `relative` with the slash that makes git read it as a directory, one that is gone from
/// the disk included.
fn as_directory(relative: &Path) -> OsString {
    let mut directory = relative.as_os_str().to_os_string();
    directory.push("/");

    directory
}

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
