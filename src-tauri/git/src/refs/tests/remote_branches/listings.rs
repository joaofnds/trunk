use git2::Repository;

use crate::refs::{AheadBehindMemo, RemoteTrackingBranch, list};
use crate::remote_name::RemoteName;

pub(super) fn names_and_remotes(repo: &mut Repository) -> Vec<(String, Option<RemoteName>)> {
    list(repo, &AheadBehindMemo::default())
        .unwrap()
        .remote
        .into_iter()
        .map(|branch| (branch.name, branch.remote))
        .collect()
}

pub(super) fn listed(name: &str, remote: Option<&str>) -> (String, Option<RemoteName>) {
    (
        name.to_owned(),
        remote.map(|remote| RemoteName(remote.to_owned())),
    )
}

pub(super) fn branch(name: &str, remote: Option<&str>) -> RemoteTrackingBranch {
    RemoteTrackingBranch {
        name: name.to_owned(),
        remote: remote.map(|remote| RemoteName(remote.to_owned())),
        tip: None,
    }
}
