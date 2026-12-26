use std::path::{Path, PathBuf};

use crate::changes::Changes;
use crate::git_dirs::{GitDirs, PathKind};
use crate::ignores::Ignores;
use crate::roots::root_forms;

#[derive(Debug, PartialEq, Eq)]
pub enum Batch {
    /// Each path relative to the worktree, or absolute where it lies outside it, as the git
    /// directory of a linked worktree does.
    Paths(Vec<(PathBuf, PathKind)>),
    Unscoped,
}

impl Batch {
    #[must_use]
    pub fn is_only(&self, kind: PathKind) -> bool {
        match self {
            Self::Paths(paths) => paths.iter().all(|&(_, changed)| changed == kind),
            Self::Unscoped => false,
        }
    }
}

pub(crate) struct Filter {
    git: GitDirs,
    root_forms: Vec<PathBuf>,
    ignores: Ignores,
}

impl Filter {
    #[must_use]
    pub(crate) fn of(root: &Path, git: GitDirs) -> Self {
        Self {
            git,
            root_forms: root_forms(root),
            ignores: Ignores::of(root),
        }
    }

    /// What of `changes` a view shows, or `None` when that is nothing. Paths git may
    /// ignore stay while its ignore rules will not read.
    #[must_use]
    pub(crate) fn batch_of(&mut self, changes: Changes) -> Option<Batch> {
        let Changes::Paths(paths) = changes else {
            return Some(Batch::Unscoped);
        };

        let mut ignores = self.ignores.view().ok();
        let mut shown = Vec::new();
        for path in paths {
            let Some(kind) = self.git.classify(&path) else {
                continue;
            };

            let path = in_the_worktree(path, &self.root_forms);
            let is_ignored = kind == PathKind::Worktree
                && ignores
                    .as_mut()
                    .is_some_and(|ignores| ignores.ignores(&path));

            if !is_ignored {
                shown.push((path, kind));
            }
        }

        (!shown.is_empty()).then_some(Batch::Paths(shown))
    }
}

fn in_the_worktree(path: PathBuf, root_forms: &[PathBuf]) -> PathBuf {
    root_forms
        .iter()
        .find_map(|form| path.strip_prefix(form).ok())
        .map(Path::to_owned)
        .unwrap_or(path)
}

#[cfg(test)]
mod tests;
