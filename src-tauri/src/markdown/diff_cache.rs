use super::block_diff::MarkdownDiff;
use super::diff_request::MarkdownDiffRequest;
use std::collections::HashMap;
use std::sync::Mutex;

const CAPACITY: usize = 128;

/// The diffs between two commits rendered so far. Any other diff moves with the
/// working tree or the index and is rendered each time.
#[derive(Default)]
pub(crate) struct MarkdownDiffCache(Mutex<HashMap<MarkdownDiffRequest, MarkdownDiff>>);

impl MarkdownDiffCache {
    pub(crate) fn get(&self, request: &MarkdownDiffRequest) -> Option<MarkdownDiff> {
        self.0.lock().unwrap().get(request).cloned()
    }

    pub(crate) fn keep(&self, request: MarkdownDiffRequest, diff: &MarkdownDiff) {
        if !request.is_between_commits() {
            return;
        }

        let mut kept = self.0.lock().unwrap();
        if kept.len() >= CAPACITY {
            kept.clear();
        }
        kept.insert(request, diff.clone());
    }
}

#[cfg(test)]
mod tests;
