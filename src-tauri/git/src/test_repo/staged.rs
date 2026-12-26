use std::path::Path;

#[cfg(test)]
use git2::IndexEntry;
use git2::Repository;

use super::repository::TestRepository;
#[cfg(test)]
use crate::index_entry::index_entry;
#[cfg(test)]
use crate::status::{self, ChangedFile};

#[cfg(test)]
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ChangedPaths {
    pub(crate) staged: Vec<String>,
    pub(crate) unstaged: Vec<String>,
}

/// What the index on disk holds at `path` now, whoever wrote it last.
pub(crate) fn staged_bytes(repo: &Repository, path: &str) -> Option<Vec<u8>> {
    let mut index = repo.index().unwrap();
    index.read(true).unwrap();
    let entry = index.get_path(Path::new(path), 0)?;

    Some(repo.find_blob(entry.id).unwrap().content().to_vec())
}

/// # Panics
///
/// When the path is not staged, or what is staged there is not UTF-8.
#[must_use]
pub fn staged_text(repo: &Repository, path: &str) -> String {
    String::from_utf8(staged_bytes(repo, path).unwrap()).unwrap()
}

impl TestRepository {
    #[cfg(test)]
    pub(crate) fn changed_paths(&self) -> ChangedPaths {
        let changed = status::working_tree(&self.repo()).unwrap();
        let paths = |files: Vec<ChangedFile>| {
            files
                .into_iter()
                .map(|file| file.path.as_text().unwrap().to_owned())
                .collect()
        };

        ChangedPaths {
            staged: paths(changed.staged),
            unstaged: paths(changed.unstaged),
        }
    }

    /// Stages `content` under `name` without writing the file. The index accepts every
    /// name git does, and a filesystem can refuse one, as APFS refuses bytes that are not
    /// UTF-8.
    #[cfg(test)]
    pub(crate) fn stage_only_in_the_index(&self, name: &[u8], content: &[u8]) {
        let repo = self.repo();
        let mut index = repo.index().unwrap();
        let id = repo.blob(content).unwrap();

        index.add(&index_entry(name, id, 0o100_644)).unwrap();
        index.write().unwrap();
    }

    /// # Panics
    ///
    /// When the file is not staged.
    #[must_use]
    pub fn staged_content(&self, file_path: &str) -> String {
        String::from_utf8_lossy(&self.staged_bytes(file_path)).into_owned()
    }

    pub(crate) fn staged_bytes(&self, file_path: &str) -> Vec<u8> {
        staged_bytes(&self.repo(), file_path)
            .unwrap_or_else(|| panic!("{file_path} is not in the index"))
    }

    #[cfg(test)]
    pub(crate) fn staged_mode(&self, file_path: &str) -> u32 {
        self.staged_entry(file_path).mode
    }

    /// The paths whose index entry differs from HEAD's tree, as the staged list shows
    /// them, in byte order whatever case folding the platform's diff sorts by.
    ///
    /// # Panics
    ///
    /// When HEAD names no commit.
    #[must_use]
    pub fn paths_staged_over_head(&self) -> Vec<String> {
        let repo = self.repo();
        let head = repo.head().unwrap().peel_to_tree().unwrap();
        let diff = repo.diff_tree_to_index(Some(&head), None, None).unwrap();
        let mut paths: Vec<String> = diff
            .deltas()
            .filter_map(|delta| delta.new_file().path().map(|p| p.display().to_string()))
            .collect();
        paths.sort();

        paths
    }

    #[cfg(test)]
    fn staged_entry(&self, file_path: &str) -> IndexEntry {
        self.repo()
            .index()
            .unwrap()
            .get_path(Path::new(file_path), 0)
            .unwrap_or_else(|| panic!("{file_path} is not in the index"))
    }
}
