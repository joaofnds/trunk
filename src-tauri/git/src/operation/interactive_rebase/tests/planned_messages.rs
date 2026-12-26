use super::fixture::{
    conflicting_once_one_is_dropped, dropped, four_commits, linear, picked,
    rebase_in_a_terminal_to_the_conflict, rebase_to_the_conflict, resolve_the_conflict, reworded,
    squashed, squashed_as, start_over,
};
use crate::git_process::on_path;
use crate::operation::in_progress::OperationInfo;
use crate::operation::rebase::{abort, resume, skip};
use crate::test_repo::{TestRepository, stage};

#[test]
fn go_to_their_own_commit_past_a_squash_nobody_wrote_one_for() {
    let (repository, [c1, c2, c3, c4]) = four_commits();

    start_over(
        &repository,
        c1,
        &[picked(c2), squashed(c3), reworded(c4, "Reworded")],
    )
    .unwrap();

    assert_eq!(repository.summaries(3), ["Reworded", "C2", "C1"]);
}

#[test]
fn of_several_squashes_in_a_row_leave_the_last_one() {
    let (repository, [c1, c2, c3, c4]) = four_commits();

    start_over(
        &repository,
        None,
        &[
            picked(c1),
            squashed_as(c2, "Combined first"),
            squashed_as(c3, "Combined last"),
            reworded(c4, "Reworded"),
        ],
    )
    .unwrap();

    assert_eq!(repository.summaries(3), ["Reworded", "Combined last"]);
}

#[test]
fn give_way_to_the_ones_git_combines_where_a_squash_has_none() {
    let (repository, [_, c2, c3, c4]) = four_commits();

    start_over(&repository, c2, &[picked(c3), squashed(c4)]).unwrap();

    assert_eq!(repository.commit_at("HEAD").message, "C3\n\nC4\n");
}

#[test]
fn never_go_from_a_skipped_commit_to_another() {
    let (repository, [base, one, two, one_again]) = linear([
        ("a.txt", "base\n", "Base"),
        ("z.txt", "one\n", "One"),
        ("z.txt", "two\n", "Two"),
        ("z.txt", "one\n", "One again"),
    ]);
    start_over(
        &repository,
        base,
        &[picked(one), dropped(two), reworded(one_again, "Reworded")],
    )
    .unwrap();

    skip(&repository.repo(), on_path).unwrap();

    assert_eq!(repository.summaries(3), ["One", "Base"]);
}

mod at_a_stop {
    use super::*;

    fn shown(repository: &TestRepository) -> Option<String> {
        OperationInfo::read(&repository.repo())
            .unwrap()
            .rebase_message
    }

    #[test]
    fn are_the_ones_shown() {
        let (repository, ids) = conflicting_once_one_is_dropped("Conflicting");

        rebase_to_the_conflict(&repository, ids, reworded(ids[3], "Planned"));

        assert_eq!(shown(&repository).as_deref(), Some("Planned"));
    }

    #[test]
    fn are_kept_for_the_commits_after_it() {
        let (repository, [base, two, three, four]) = linear([
            ("g.txt", "one\n", "One"),
            ("g.txt", "two\n", "Two"),
            ("g.txt", "three\n", "Three"),
            ("g.txt", "four\n", "Four"),
        ]);
        start_over(
            &repository,
            base,
            &[dropped(two), picked(three), reworded(four, "Reworded")],
        )
        .unwrap();
        stage(&repository.repo(), &[("g.txt", "three\n")]);

        resume(&repository.repo(), None, on_path).unwrap();

        assert_eq!(repository.summaries(3), ["Reworded", "Three", "One"]);
    }

    #[test]
    fn give_way_to_the_one_typed_there_for_a_reword() {
        let (repository, ids) = conflicting_once_one_is_dropped("Conflicting");
        rebase_to_the_conflict(&repository, ids, reworded(ids[3], "Planned"));
        resolve_the_conflict(&repository);

        resume(&repository.repo(), Some("Typed"), on_path).unwrap();

        assert_eq!(repository.commit_at("HEAD").message, "Typed\n");
    }

    #[test]
    fn give_way_to_the_one_typed_there_for_a_squash() {
        let (repository, ids) = conflicting_once_one_is_dropped("Conflicting");
        rebase_to_the_conflict(&repository, ids, squashed_as(ids[3], "Planned for both"));
        resolve_the_conflict(&repository);

        resume(&repository.repo(), Some("Typed for both"), on_path).unwrap();

        assert_eq!(repository.commit_at("HEAD").message, "Typed for both\n");
    }

    #[test]
    fn are_forgotten_once_the_rebase_is_aborted() {
        let (repository, ids) = conflicting_once_one_is_dropped("Conflicting");
        rebase_to_the_conflict(&repository, ids, reworded(ids[3], "Planned"));
        abort(&repository.repo(), on_path).unwrap();
        rebase_in_a_terminal_to_the_conflict(&repository);
        resolve_the_conflict(&repository);

        resume(&repository.repo(), None, on_path).unwrap();

        assert_eq!(repository.commit_at("HEAD").summary, "Conflicting");
    }
}
