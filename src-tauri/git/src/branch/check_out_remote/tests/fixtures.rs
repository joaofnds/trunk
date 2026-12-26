use crate::ref_name::RefName;
use crate::test_repo::{TestRepository, git};

pub(crate) fn remote_branch(name: &str) -> RefName {
    RefName(format!("refs/remotes/{name}"))
}

pub(crate) fn upstream_of(repository: &TestRepository, branch: &str) -> String {
    let asked = format!("{branch}@{{upstream}}");

    git(
        repository.repo_path(),
        &["rev-parse", "--abbrev-ref", &asked],
    )
}
