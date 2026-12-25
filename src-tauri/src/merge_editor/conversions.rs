use std::collections::HashMap;
use std::path::Path;

use trunk_git::error::TrunkError;

use super::index::stage_error;

mod libgit2;
mod user_git;
mod who_reads;

const ATTRIBUTES: [&str; 6] = [
    "text",
    "crlf",
    "eol",
    "ident",
    "working-tree-encoding",
    "filter",
];
const CORE: [&str; 4] = [
    "core.autocrlf",
    "core.eol",
    "core.safecrlf",
    "core.checkroundtripencoding",
];
const DRIVER: [&str; 3] = ["clean", "process", "required"];

/// What decides how git converts the paths of a mark on their way into the index, read
/// before the conversion so that a change to it can be told after.
#[derive(Default)]
pub(in crate::merge_editor) struct CleanConversions {
    core: Vec<Vec<u8>>,
    paths: HashMap<Vec<u8>, Vec<Vec<u8>>>,
}

impl CleanConversions {
    pub(in crate::merge_editor) fn read<'a>(
        repo: &git2::Repository,
        index: &Path,
        paths: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, TrunkError> {
        // A fresh handle avoids reusing attribute entries cached by the initial
        // read (e.g. an equal-length rewrite in the same timestamp tick).
        let current = git2::Repository::open(repo.path())?;
        let config = current.config()?.snapshot()?;
        let paths: Vec<_> = paths.into_iter().collect();
        let read = if who_reads::requires_user_git(&config)? {
            None
        } else {
            libgit2::read(&current, &config, &paths)?
        };

        read.map_or_else(|| user_git::read(repo, index, &paths), Ok)
    }

    pub(in crate::merge_editor) fn validate(
        &self,
        repo: &git2::Repository,
        index: &Path,
        paths: &[&str],
    ) -> Result<(), TrunkError> {
        if paths.is_empty() {
            return Ok(());
        }

        let current = Self::read(repo, index, paths.iter().copied())?;
        for path in paths {
            let before = self.paths.get(path.as_bytes());
            if before.is_none()
                || self.core != current.core
                || before != current.paths.get(path.as_bytes())
            {
                return Err(stage_error(format!(
                    "Git's conversion rules changed for {path}. Review the rules and retry staging."
                )));
            }
        }

        Ok(())
    }
}
