use crate::commit_id::CommitId;
use crate::git_process::on_path;
use crate::operation::in_progress::{Operation, OperationCommit, RebaseOnto};
use crate::operation::rebase;
use crate::operation::rebase_files::RebaseProgress;
use crate::ref_name::RefName;
use crate::test_repo::{TestRepository, git, git_that_stops};

pub(super) fn stop_on_main(repository: &TestRepository) {
    let main = RefName("main".to_owned());

    rebase::start(&repository.repo(), &main, on_path).unwrap();
}

pub(super) fn of_feature(repository: &TestRepository, onto: RebaseOnto) -> Operation {
    Operation::Rebase {
        branch: Some("feature".to_owned()),
        onto: Some(onto),
        commit: Some(OperationCommit {
            oid: repository.id_of("feature"),
            summary: "Feature commit".to_owned(),
        }),
        progress: Some(RebaseProgress { step: 1, of: 1 }),
        message: Some("Feature commit".to_owned()),
    }
}

pub(super) const fn onto_commit(commit: CommitId) -> RebaseOnto {
    RebaseOnto {
        commit,
        branch: None,
    }
}

pub(super) fn onto_main(repository: &TestRepository) -> RebaseOnto {
    RebaseOnto {
        commit: repository.id_of("main"),
        branch: Some("main".to_owned()),
    }
}

pub(super) fn stopped_in_a_list_edited_with(editor: &str) -> TestRepository {
    let repository = on_feature_with_a_list_edited_with(editor);
    git_that_stops(repository.repo_path(), &["rebase", "--interactive", "main"]);

    repository
}

/// Git exits with success where its list says to pause.
pub(super) fn paused_by_a_list_edited_with(editor: &str) -> TestRepository {
    let repository = on_feature_with_a_list_edited_with(editor);
    git(repository.repo_path(), &["rebase", "--interactive", "main"]);

    repository
}

/// `feature` has two commits over `main`, and only the second one conflicts with it.
fn on_feature_with_a_list_edited_with(editor: &str) -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .with_file("other.txt", "other")
        .with_commit("First on feature")
        .with_file("file.txt", "feature content")
        .with_commit("Second on feature")
        .build();
    repository.set_config(&[("sequence.editor", editor)]);

    repository
}

pub(super) fn commit_left_to_apply(repository: &TestRepository) -> Option<OperationCommit> {
    match Operation::under_way(&repository.repo()) {
        Ok(Some(Operation::Rebase { commit, .. })) => commit,
        other => panic!("no rebase is under way: {other:?}"),
    }
}
