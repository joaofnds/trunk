use crate::common::context::TestContext;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_lib::commands::diff;
use trunk_lib::commands::diff::CommitDetail;
use trunk_lib::file_diff::FileDiff;

impl TestContext {
    pub fn diff_unstaged(&self, file_path: &str) -> Result<Vec<FileDiff>, TrunkError> {
        diff::diff_unstaged_inner(
            self.path(),
            file_path,
            self.state_map(),
            &DiffRequestOptions::default(),
        )
    }

    pub fn diff_unstaged_with_options(
        &self,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<Vec<FileDiff>, TrunkError> {
        diff::diff_unstaged_inner(self.path(), file_path, self.state_map(), options)
    }

    pub fn diff_staged(&self, file_path: &str) -> Result<Vec<FileDiff>, TrunkError> {
        diff::diff_staged_inner(
            self.path(),
            file_path,
            self.state_map(),
            &DiffRequestOptions::default(),
        )
    }

    pub fn diff_staged_with_options(
        &self,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<Vec<FileDiff>, TrunkError> {
        diff::diff_staged_inner(self.path(), file_path, self.state_map(), options)
    }

    pub fn get_commit_detail(&self, oid: &str) -> Result<CommitDetail, TrunkError> {
        diff::get_commit_detail_inner(self.path(), oid.parse()?, self.state_map())
    }

    pub fn list_commit_files(&self, oid: &str) -> Result<Vec<FileDiff>, TrunkError> {
        diff::list_commit_files_inner(self.path(), oid.parse()?, self.state_map())
    }

    pub fn diff_commit_file(
        &self,
        oid: &str,
        file_path: &str,
    ) -> Result<Vec<FileDiff>, TrunkError> {
        diff::diff_commit_file_inner(
            self.path(),
            oid.parse()?,
            file_path,
            self.state_map(),
            &DiffRequestOptions::default(),
        )
    }

    pub fn diff_commit_file_with_options(
        &self,
        oid: &str,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<Vec<FileDiff>, TrunkError> {
        diff::diff_commit_file_inner(
            self.path(),
            oid.parse()?,
            file_path,
            self.state_map(),
            options,
        )
    }

    pub fn file_version(
        &self,
        oid: &str,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<Vec<FileDiff>, TrunkError> {
        diff::file_version_inner(
            self.path(),
            oid.parse()?,
            file_path,
            self.state_map(),
            options,
        )
    }

    /// Diff with enrichment (syntax + word diff). `diff_unstaged_inner` already
    /// enriches its output, so this is an alias — kept for its ten call sites.
    pub fn diff_unstaged_enriched(&self, file_path: &str) -> Result<Vec<FileDiff>, TrunkError> {
        self.diff_unstaged(file_path)
    }
}

impl TestContext {
    pub fn list_compare_files(
        &self,
        base_oid: Option<&str>,
        target_oid: &str,
    ) -> Result<Vec<FileDiff>, TrunkError> {
        diff::list_compare_files_inner(
            self.path(),
            side(base_oid)?,
            target_oid.parse()?,
            self.state_map(),
        )
    }

    pub fn diff_compare_file(
        &self,
        base_oid: Option<&str>,
        target_oid: &str,
        file_path: &str,
    ) -> Result<Vec<FileDiff>, TrunkError> {
        self.diff_compare_file_with_options(
            base_oid,
            target_oid,
            file_path,
            &DiffRequestOptions::default(),
        )
    }

    pub fn diff_compare_file_with_options(
        &self,
        base_oid: Option<&str>,
        target_oid: &str,
        file_path: &str,
        options: &DiffRequestOptions,
    ) -> Result<Vec<FileDiff>, TrunkError> {
        diff::diff_compare_file_inner(
            self.path(),
            side(base_oid)?,
            target_oid.parse()?,
            file_path,
            self.state_map(),
            options,
        )
    }
}

impl TestContext {
    pub fn compare_stat(
        &self,
        base_oid: Option<&str>,
        target_oid: &str,
    ) -> Result<trunk_lib::diff_stat::DiffStat, TrunkError> {
        diff::compare_stat_inner(
            self.path(),
            side(base_oid)?,
            target_oid.parse()?,
            self.state_map(),
        )
    }
}

fn side(oid: Option<&str>) -> Result<Option<CommitId>, TrunkError> {
    oid.map(str::parse).transpose()
}
