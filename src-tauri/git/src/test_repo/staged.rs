use std::path::Path;

use git2::IndexEntry;

use super::repository::TestRepository;
use crate::index_entry::index_entry;

impl TestRepository {
    /// Stages `content` under `name` without writing the file. The index accepts every
    /// name git does, and a filesystem can refuse one, as APFS refuses bytes that are not
    /// UTF-8.
    ///
    /// # Panics
    ///
    /// When the index will not read or write.
    pub fn stage_only_in_the_index(&self, name: &[u8], content: &[u8]) {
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

    /// # Panics
    ///
    /// When the file is not staged.
    #[must_use]
    pub fn staged_bytes(&self, file_path: &str) -> Vec<u8> {
        let repo = self.repo();
        let blob = repo.find_blob(self.staged_entry(file_path).id).unwrap();

        blob.content().to_vec()
    }

    /// # Panics
    ///
    /// When the file is not staged.
    #[must_use]
    pub fn staged_mode(&self, file_path: &str) -> u32 {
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

    fn staged_entry(&self, file_path: &str) -> IndexEntry {
        self.repo()
            .index()
            .unwrap()
            .get_path(Path::new(file_path), 0)
            .unwrap_or_else(|| panic!("{file_path} is not in the index"))
    }
}
