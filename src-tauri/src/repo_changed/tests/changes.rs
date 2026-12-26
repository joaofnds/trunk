use crate::repo_changed::{RepoChanged, WhatChanged};
use crate::repo_path::fixture::REPO;

pub(super) fn files<const N: usize>(paths: [&str; N]) -> RepoChanged {
    RepoChanged {
        repo: REPO.clone(),
        change: WhatChanged::Files {
            paths: paths.map(str::to_owned).to_vec(),
        },
    }
}
