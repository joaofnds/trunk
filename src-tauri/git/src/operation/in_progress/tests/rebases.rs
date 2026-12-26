use crate::commit_id::CommitId;
use crate::git_process::on_path;
use crate::operation::in_progress::{Operation, RebaseOnto};
use crate::operation::rebase;
use crate::operation::rebase_files::RebaseProgress;
use crate::ref_name::RefName;
use crate::test_repo::TestRepository;

pub(super) fn stop_on_main(repository: &TestRepository) {
    let main = RefName("main".to_owned());

    rebase::start(&repository.repo(), &main, on_path).unwrap();
}

pub(super) fn of_feature(onto_branch: Option<&str>, onto: CommitId) -> Operation {
    Operation::Rebase {
        branch: Some("feature".to_owned()),
        onto: Some(RebaseOnto {
            commit: onto,
            branch: onto_branch.map(str::to_owned),
        }),
        progress: Some(RebaseProgress { step: 1, of: 1 }),
        message: Some("Feature commit".to_owned()),
    }
}
