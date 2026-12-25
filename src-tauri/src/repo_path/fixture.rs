use std::sync::LazyLock;

use super::RepoPath;

pub(crate) static REPO: LazyLock<RepoPath> = LazyLock::new(|| "/repo".into());
