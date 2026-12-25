use crate::common::context::TestContext;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_git::status::ChangedFile;
use trunk_lib::commands::diff::CommitDetail;
use trunk_lib::diff_stat::DiffStat;
use trunk_lib::file_diff::{self, Comparison, FileDiff};

/// A driver that reads one file's diff expects the file to have one. A test of a file
/// with no change asks `has_unstaged_diff` or `has_staged_diff`.
impl TestContext {
    pub(crate) fn has_unstaged_diff(&self, file_path: &str) -> bool {
        file_diff::unstaged_file(&self.repo(), file_path, &DiffRequestOptions::default())
            .unwrap()
            .is_some()
    }

    pub(crate) fn has_staged_diff(&self, file_path: &str) -> bool {
        file_diff::staged_file(&self.repo(), file_path, &DiffRequestOptions::default())
            .unwrap()
            .is_some()
    }

    pub(crate) fn diff_unstaged(&self, file_path: &str) -> Result<FileDiff, TrunkError> {
        self.diff_unstaged_with_options(file_path, &DiffRequestOptions::default())
    }

    pub(crate) fn diff_unstaged_with_options(
        &self,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<FileDiff, TrunkError> {
        file_diff::unstaged_file(&self.repo(), file_path, options).map(changed)
    }

    pub(crate) fn diff_staged(&self, file_path: &str) -> Result<FileDiff, TrunkError> {
        self.diff_staged_with_options(file_path, &DiffRequestOptions::default())
    }

    pub(crate) fn diff_staged_with_options(
        &self,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<FileDiff, TrunkError> {
        file_diff::staged_file(&self.repo(), file_path, options).map(changed)
    }

    pub(crate) fn get_commit_detail(&self, oid: &str) -> Result<CommitDetail, TrunkError> {
        CommitDetail::read(&mut self.repo(), oid.parse()?)
    }

    pub(crate) fn list_commit_files(&self, oid: &str) -> Result<Vec<ChangedFile>, TrunkError> {
        file_diff::commit_files(&self.repo(), oid.parse()?)
    }

    pub(crate) fn diff_commit_file(
        &self,
        oid: &str,
        file_path: &str,
    ) -> Result<FileDiff, TrunkError> {
        self.diff_commit_file_with_options(oid, file_path, &DiffRequestOptions::default())
    }

    pub(crate) fn diff_commit_file_with_options(
        &self,
        oid: &str,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<FileDiff, TrunkError> {
        file_diff::commit_file(&self.repo(), oid.parse()?, file_path, options).map(changed)
    }

    pub(crate) fn file_version(
        &self,
        oid: &str,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<FileDiff, TrunkError> {
        file_diff::file_version(&self.repo(), oid.parse()?, file_path, options).map(changed)
    }
}

impl TestContext {
    pub(crate) fn list_compare_files(
        &self,
        base_oid: Option<&str>,
        target_oid: &str,
    ) -> Result<Vec<ChangedFile>, TrunkError> {
        Comparison {
            base: side(base_oid)?,
            target: target_oid.parse()?,
        }
        .files(&self.repo())
    }

    pub(crate) fn diff_compare_file(
        &self,
        base_oid: Option<&str>,
        target_oid: &str,
        file_path: &str,
    ) -> Result<FileDiff, TrunkError> {
        self.diff_compare_file_with_options(
            base_oid,
            target_oid,
            file_path,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn diff_compare_file_with_options(
        &self,
        base_oid: Option<&str>,
        target_oid: &str,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<FileDiff, TrunkError> {
        Comparison {
            base: side(base_oid)?,
            target: target_oid.parse()?,
        }
        .file(&self.repo(), file_path, options)
        .map(changed)
    }
}

impl TestContext {
    pub(crate) fn compare_stat(
        &self,
        base_oid: Option<&str>,
        target_oid: &str,
    ) -> Result<DiffStat, TrunkError> {
        Comparison {
            base: side(base_oid)?,
            target: target_oid.parse()?,
        }
        .stat(&self.repo())
    }
}

const fn changed(file: Option<FileDiff>) -> FileDiff {
    file.expect("the file has no diff")
}

fn side(oid: Option<&str>) -> Result<Option<CommitId>, TrunkError> {
    oid.map(str::parse).transpose()
}
