use trunk_lib::repo_changed::{RepoChanged, WhatChanged};

pub(crate) fn files_in(change: &RepoChanged) -> &[String] {
    let WhatChanged::Files { paths } = &change.change else {
        return &[];
    };

    paths
}
