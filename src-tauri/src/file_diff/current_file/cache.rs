use super::{binary_current_file_diff, build_current_file_diff, working_tree_id};
use crate::file_diff::{DiffHunk, DiffLine, FileDiff};
use crate::syntax::MergedSpan;
use std::mem::size_of;
use std::sync::{Arc, Mutex, MutexGuard};
use trunk_git::blob_reader::{WorkingTreeFile, read_tracked_working_tree_file};
use trunk_git::error::TrunkError;

const RETAINED_BYTES_MAX: usize = 2 * 1024 * 1024;

/// The last file shown, which every blocking thread shares so that reopening it is
/// quick. A hit still requires a fresh secure read.
#[derive(Clone, Default)]
pub(crate) struct CurrentSourceCache(Arc<Mutex<Option<Entry>>>);

struct Entry {
    path: String,
    bytes: Vec<u8>,
    result: Arc<FileDiff>,
}

impl CurrentSourceCache {
    /// Read and display one indexed working-tree file, reusing only the last
    /// matching text result after validating the current path and bytes.
    ///
    /// # Errors
    ///
    /// Returns the secure working-tree reader's error when the path is absent,
    /// no longer indexed, or cannot be read.
    ///
    /// # Panics
    ///
    /// Panics if the cache lock is poisoned.
    pub(crate) fn current_file_diff(
        &self,
        repo: &git2::Repository,
        file_path: &str,
    ) -> Result<Arc<FileDiff>, TrunkError> {
        let bytes = match read_tracked_working_tree_file(repo, file_path)? {
            WorkingTreeFile::Binary { size } => {
                self.replace(None);
                return Ok(Arc::new(binary_current_file_diff(file_path, size)));
            }
            WorkingTreeFile::Text(bytes) => bytes,
        };
        let id = working_tree_id(repo, file_path, &bytes);
        if let Some(result) = self.matching(file_path, &bytes, id.as_deref()) {
            return Ok(result);
        }

        // Parsing can take tens of milliseconds, so it never runs under the lock.
        let result = Arc::new(build_current_file_diff(file_path, bytes.clone(), id));
        let entry = Entry {
            path: file_path.to_string(),
            bytes,
            result: Arc::clone(&result),
        };
        self.replace((entry.retained_bytes() <= RETAINED_BYTES_MAX).then_some(entry));

        Ok(result)
    }

    fn matching(&self, path: &str, bytes: &[u8], id: Option<&str>) -> Option<Arc<FileDiff>> {
        self.entry()
            .as_ref()
            .filter(|entry| {
                entry.path == path && entry.bytes == bytes && entry.result.new_id.as_deref() == id
            })
            .map(|entry| Arc::clone(&entry.result))
    }

    /// Put `entry` in the place of the last one, which is dropped once the lock is
    /// released.
    fn replace(&self, entry: Option<Entry>) {
        let previous = std::mem::replace(&mut *self.entry(), entry);
        drop(previous);
    }

    fn entry(&self) -> MutexGuard<'_, Option<Entry>> {
        self.0.lock().expect("current source cache lock poisoned")
    }
}

impl Entry {
    /// Counts the owned capacity retained by an entry, including nested diff
    /// collections and strings. The Arc control block is an approximate allowance.
    fn retained_bytes(&self) -> usize {
        let file = self.result.as_ref();

        size_of::<Self>()
            + self.path.capacity()
            + self.bytes.capacity()
            + size_of::<FileDiff>()
            + 2 * size_of::<usize>()
            + file.path.capacity()
            + file.old_path.as_ref().map_or(0, String::capacity)
            + file.hunks.capacity() * size_of::<DiffHunk>()
            + file.hunks.iter().map(hunk_bytes).sum::<usize>()
    }
}

fn hunk_bytes(hunk: &DiffHunk) -> usize {
    hunk.header.capacity()
        + hunk.lines.capacity() * size_of::<DiffLine>()
        + hunk.lines.iter().map(line_bytes).sum::<usize>()
}

fn line_bytes(line: &DiffLine) -> usize {
    let classes: usize = line
        .spans
        .iter()
        .map(|span| span.syntax_class.capacity())
        .sum();

    line.content.capacity() + line.spans.capacity() * size_of::<MergedSpan>() + classes
}
