use trunk_git::branch_name::BranchName;
use trunk_git::remote_name::RemoteName;

// --- PushTarget::read tests ---

pub(crate) fn remote_named(name: &str) -> RemoteName {
    RemoteName(name.to_owned())
}

pub(crate) fn branch_named(name: &str) -> BranchName {
    name.parse().unwrap()
}
