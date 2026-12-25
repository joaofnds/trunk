use std::sync::LazyLock;

use super::RepoPath;

/// The repository a test with only one has open.
pub(crate) static REPO: LazyLock<RepoPath> = LazyLock::new(|| "/repo".into());
