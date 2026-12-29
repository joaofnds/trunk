use crate::git_process::on_path;
use crate::push_target::PushTarget;
use crate::remote_name::RemoteName;
use crate::test_repo::TestRepository;

pub(super) fn on_main() -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build()
}

pub(super) fn read(context: &TestRepository) -> PushTarget {
    PushTarget::read(&context.repo(), on_path).unwrap()
}

pub(super) fn target(remote: &str, branch: &str) -> PushTarget {
    PushTarget {
        remote: Some(RemoteName(remote.to_owned())),
        branch: Some(branch.parse().unwrap()),
    }
}
