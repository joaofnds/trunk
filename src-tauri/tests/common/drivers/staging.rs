use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_git::shown_hunk::ShownHunk;
use trunk_git::staging::{self, LineActionOutcome, LineSelection};
use trunk_lib::commands::staging::WorkingTreeStatus;
use trunk_lib::file_diff::FileDiff;
use trunk_lib::user_git;

use crate::common::context::TestContext;

impl TestContext {
    pub(crate) fn get_status(&self) -> Result<WorkingTreeStatus, TrunkError> {
        WorkingTreeStatus::read(&self.repo())
    }

    pub(crate) fn stage_file(&self, file_path: &str) -> Result<(), TrunkError> {
        staging::stage_paths(&self.repo(), &[file_path], user_git::command)
    }

    pub(crate) fn unstage_file(&self, file_path: &str) -> Result<(), TrunkError> {
        staging::unstage_paths(&self.repo(), &[file_path])
    }

    pub(crate) fn discard_file(&self, file_path: &str) -> Result<(), TrunkError> {
        staging::discard_paths(&self.repo(), &[file_path])
    }

    pub(crate) fn discard_files(&self, file_paths: &[&str]) -> Result<(), TrunkError> {
        let paths: Vec<String> = file_paths
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        staging::discard_paths(&self.repo(), &paths)
    }

    pub(crate) fn discard_all(&self) -> Result<(), TrunkError> {
        let shown = self.get_status()?.unstaged;
        let paths: Vec<&str> = shown.iter().map(|file| file.path.text.as_str()).collect();
        self.discard_all_of(&paths)
    }

    pub(crate) fn discard_all_of(&self, confirmed: &[&str]) -> Result<(), TrunkError> {
        let paths: Vec<String> = confirmed.iter().map(|path| (*path).to_owned()).collect();
        staging::discard_all(&self.repo(), &paths)
    }

    pub(crate) fn stage_all(&self) -> Result<(), TrunkError> {
        staging::stage_all(&self.repo(), user_git::command)
    }

    pub(crate) fn shown_unstaged_hunk(&self, file_path: &str, hunk_index: u32) -> ShownHunk {
        self.shown_unstaged_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn shown_unstaged_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> ShownHunk {
        let diff = self
            .diff_unstaged_with_options(file_path, options)
            .expect("diff_unstaged failed");
        shown(&diff, hunk_index)
    }

    pub(crate) fn shown_staged_hunk(&self, file_path: &str, hunk_index: u32) -> ShownHunk {
        self.shown_staged_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn shown_staged_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> ShownHunk {
        let diff = self
            .diff_staged_with_options(file_path, options)
            .expect("diff_staged failed");
        shown(&diff, hunk_index)
    }

    pub(crate) fn stage_hunk(
        &self,
        file_path: &str,
        hunk_index: u32,
    ) -> Result<LineActionOutcome, TrunkError> {
        self.stage_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn stage_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_unstaged_hunk_with_options(file_path, hunk_index, options);
        staging::stage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            options,
        )
    }

    pub(crate) fn stage_shown_hunk(
        &self,
        file_path: &str,
        shown: &ShownHunk,
    ) -> Result<LineActionOutcome, TrunkError> {
        staging::stage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn unstage_hunk(
        &self,
        file_path: &str,
        hunk_index: u32,
    ) -> Result<LineActionOutcome, TrunkError> {
        self.unstage_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn unstage_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_staged_hunk_with_options(file_path, hunk_index, options);
        staging::unstage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            options,
        )
    }

    pub(crate) fn unstage_shown_hunk(
        &self,
        file_path: &str,
        shown: &ShownHunk,
    ) -> Result<LineActionOutcome, TrunkError> {
        staging::unstage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn discard_hunk(
        &self,
        file_path: &str,
        hunk_index: u32,
    ) -> Result<LineActionOutcome, TrunkError> {
        self.discard_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn discard_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_unstaged_hunk_with_options(file_path, hunk_index, options);
        staging::discard_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            options,
        )
    }

    pub(crate) fn discard_shown_hunk(
        &self,
        file_path: &str,
        shown: &ShownHunk,
    ) -> Result<LineActionOutcome, TrunkError> {
        staging::discard_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn unstage_all(&self) -> Result<(), TrunkError> {
        staging::unstage_all(&self.repo())
    }

    pub(crate) fn stage_lines(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
    ) -> Result<LineActionOutcome, TrunkError> {
        self.stage_lines_with_options(
            file_path,
            hunk_index,
            line_indices,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn stage_lines_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_unstaged_hunk_with_options(file_path, hunk_index, options);
        staging::stage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::Lines(line_indices),
            options,
        )
    }

    pub(crate) fn stage_shown_lines(
        &self,
        file_path: &str,
        shown: &ShownHunk,
        line_indices: &[u32],
    ) -> Result<LineActionOutcome, TrunkError> {
        staging::stage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::Lines(line_indices),
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn unstage_lines(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
    ) -> Result<LineActionOutcome, TrunkError> {
        self.unstage_lines_with_options(
            file_path,
            hunk_index,
            line_indices,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn unstage_lines_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_staged_hunk_with_options(file_path, hunk_index, options);
        staging::unstage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::Lines(line_indices),
            options,
        )
    }

    pub(crate) fn discard_lines(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
    ) -> Result<LineActionOutcome, TrunkError> {
        self.discard_lines_with_options(
            file_path,
            hunk_index,
            line_indices,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn discard_lines_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_unstaged_hunk_with_options(file_path, hunk_index, options);
        staging::discard_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::Lines(line_indices),
            options,
        )
    }

    pub(crate) fn stage_files(&self, file_paths: &[&str]) -> Result<(), TrunkError> {
        let paths: Vec<String> = file_paths
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        staging::stage_paths(&self.repo(), &paths, user_git::command)
    }

    pub(crate) fn unstage_files(&self, file_paths: &[&str]) -> Result<(), TrunkError> {
        let paths: Vec<String> = file_paths
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        staging::unstage_paths(&self.repo(), &paths)
    }
}

fn shown(diff: &FileDiff, hunk_index: u32) -> ShownHunk {
    let hunk = &diff.hunks[hunk_index as usize];

    ShownHunk {
        old_start: hunk.old_start,
        fingerprint: hunk.fingerprint.clone().expect("actionable hunk"),
    }
}
