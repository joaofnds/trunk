use super::fixture::{dropped, four_commits, linear, picked, reworded, start_over};
use crate::commit_id::CommitId;
use crate::test_repo::{TestRepository, git};

/// Has git move the branches a rebase passes, and puts `along` on `commit`.
fn moving_a_branch_on(repository: &TestRepository, commit: CommitId) {
    repository.set_config(&[("rebase.updateRefs", "true")]);
    git(
        repository.repo_path(),
        &["branch", "along", &commit.to_string()],
    );
}

#[test]
fn a_branch_moves_with_its_commit() {
    let (repository, [c1, c2, c3, c4]) = four_commits();
    moving_a_branch_on(&repository, c3);

    start_over(&repository, c1, &[picked(c3), picked(c2), picked(c4)]).unwrap();

    assert_eq!(repository.summaries(4), ["C4", "C2", "C3", "C1"]);
    assert_eq!(repository.id_of("along"), repository.id_of("HEAD~2"));
}

#[test]
fn a_branch_moves_with_its_commit_where_git_shortens_its_commands() {
    let (repository, [c1, c2, c3, c4]) = four_commits();
    repository.set_config(&[("rebase.abbreviateCommands", "true")]);
    moving_a_branch_on(&repository, c3);

    start_over(
        &repository,
        c1,
        &[reworded(c2, "Rewritten"), picked(c3), picked(c4)],
    )
    .unwrap();

    assert_eq!(repository.summaries(4), ["C4", "C3", "Rewritten", "C1"]);
    assert_eq!(repository.id_of("along"), repository.id_of("HEAD~1"));
}

#[test]
fn a_branch_whose_commit_is_dropped_moves_to_the_one_before() {
    let (repository, [c1, c2, c3, c4]) = four_commits();
    moving_a_branch_on(&repository, c3);

    start_over(
        &repository,
        c1,
        &[reworded(c2, "Rewritten"), dropped(c3), picked(c4)],
    )
    .unwrap();

    assert_eq!(repository.commit_at("along").summary, "Rewritten");
}

#[test]
fn a_branch_stays_with_its_commit_where_git_would_move_a_fixup_beside_it() {
    let (repository, [base, target, next, fixup]) = linear([
        ("base.txt", "base", "Base"),
        ("target.txt", "target", "Target"),
        ("next.txt", "next", "Next"),
        ("fixup.txt", "fixup", "fixup! Target"),
    ]);
    repository.set_config(&[("rebase.autoSquash", "true")]);
    moving_a_branch_on(&repository, target);

    start_over(
        &repository,
        base,
        &[reworded(target, "Rewritten"), picked(next), picked(fixup)],
    )
    .unwrap();

    assert_eq!(repository.commit_at("along").summary, "Rewritten");
}
