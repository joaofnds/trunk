use super::fixture::{
    conflicting_once_one_is_dropped, four_commits, picked, rebase_in_a_terminal_to_the_conflict,
    resolve_the_conflict, reworded, squashed, squashed_as, start_over,
};
use crate::git_process::on_path;
use crate::operation::in_progress::OperationInfo;
use crate::operation::rebase::resume;
use crate::test_repo::TestRepository;

const WITH_COMMENTS: &str = "#123 fix the crash\n\n# Steps\nrun it";

fn message_of_head(repository: &TestRepository) -> String {
    repository.commit_at("HEAD").message.trim_end().to_owned()
}

#[test]
fn stay_in_a_reworded_message() {
    let (repository, [_, _, c3, c4]) = four_commits();

    start_over(&repository, c3, &[reworded(c4, WITH_COMMENTS)]).unwrap();

    assert_eq!(message_of_head(&repository), WITH_COMMENTS);
}

#[test]
fn stay_in_a_squashed_message() {
    let (repository, [_, c2, c3, c4]) = four_commits();

    start_over(
        &repository,
        c2,
        &[picked(c3), squashed_as(c4, WITH_COMMENTS)],
    )
    .unwrap();

    assert_eq!(message_of_head(&repository), WITH_COMMENTS);
}

#[test]
fn stay_in_the_message_typed_at_a_stop() {
    let (repository, _) = conflicting_once_one_is_dropped("Conflicting");
    rebase_in_a_terminal_to_the_conflict(&repository);
    resolve_the_conflict(&repository);

    resume(&repository.repo(), Some(WITH_COMMENTS), on_path).unwrap();

    assert_eq!(message_of_head(&repository), WITH_COMMENTS);
}

#[test]
fn are_shown_at_a_stop_without_the_list_of_conflicts_git_adds() {
    let (repository, _) = conflicting_once_one_is_dropped(WITH_COMMENTS);

    rebase_in_a_terminal_to_the_conflict(&repository);

    let shown = OperationInfo::read(&repository.repo())
        .unwrap()
        .rebase_message;
    assert_eq!(shown.as_deref(), Some(WITH_COMMENTS));
}

#[test]
fn stay_where_the_message_shown_at_a_stop_is_left_alone() {
    let (repository, _) = conflicting_once_one_is_dropped(WITH_COMMENTS);
    rebase_in_a_terminal_to_the_conflict(&repository);
    resolve_the_conflict(&repository);

    resume(&repository.repo(), None, on_path).unwrap();

    assert_eq!(message_of_head(&repository), WITH_COMMENTS);
}

/// Git finds the diff it can add under a message by the comment above it.
#[test]
fn of_gits_own_are_never_left_in_a_message_nobody_wrote() {
    let (repository, [_, c2, c3, c4]) = four_commits();
    repository.set_config(&[("commit.verbose", "true")]);

    start_over(&repository, c2, &[picked(c3), squashed(c4)]).unwrap();

    assert_eq!(message_of_head(&repository), "C3\n\nC4");
}
