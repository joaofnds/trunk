use std::path::{Path, PathBuf};

use crate::changes::Changes;
use crate::git_dirs::{GitDirs, PathKind};
use crate::ignores::Ignores;

#[derive(Debug, PartialEq, Eq)]
pub enum Batch {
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

pub struct Filter {
    git: GitDirs,
    ignores: Ignores,
}

impl Filter {
    #[must_use]
    pub fn of(root: &Path, git: GitDirs) -> Self {
        Self {
            git,
            ignores: Ignores::of(root),
        }
    }

    /// What of `changes` a view shows, or `None` when that is nothing. Paths git may
    /// ignore stay while its ignore rules will not read.
    #[must_use]
    pub fn batch_of(&mut self, changes: Changes) -> Option<Batch> {
        let Changes::Paths(paths) = changes else {
            return Some(Batch::Unscoped);
        };

        let mut ignores = self.ignores.view().ok();
        let mut shown = Vec::new();
        for path in paths {
            let Some(kind) = self.git.classify(&path) else {
                continue;
            };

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

#[cfg(test)]
mod tests;
