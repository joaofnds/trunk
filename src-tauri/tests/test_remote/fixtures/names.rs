use trunk_git::branch_name::BranchName;
use trunk_git::remote_name::RemoteName;

// --- PushTarget::read tests ---

pub fn remote_named(name: &str) -> RemoteName {
    RemoteName(name.to_owned())
}

pub fn branch_named(name: &str) -> BranchName {
    name.parse().unwrap()
}
