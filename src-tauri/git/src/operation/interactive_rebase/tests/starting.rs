use super::fixture::{
    conflicting_once_one_is_dropped, dropped, four_commits, list_from, picked, reworded,
    start_from, start_over, stopped_on, with_a_merge,
};
use crate::operation::conflict_stop::Outcome;
use crate::operation::interactive_rebase::RebaseTodoAction;
use crate::test_repo::stops::is_rebasing;

#[test]
fn replays_the_commits_in_the_order_of_the_list() {
    let (repository, [_, c2, c3, c4]) = four_commits();
    let listed = list_from(&repository, c2).unwrap();

    let started = start_from(&repository, &listed, &[picked(c3), picked(c4), picked(c2)]);

    assert_eq!(started, Ok(Outcome::Landed));
    assert!(!is_rebasing(&repository));
    assert_eq!(repository.summaries(4), ["C2", "C4", "C3", "C1"]);
}

#[test]
fn replays_the_root_commit_after_another() {
    let (repository, [c1, c2, c3, c4]) = four_commits();
    let listed = list_from(&repository, c1).unwrap();

    let started = start_from(
        &repository,
        &listed,
        &[picked(c2), picked(c1), picked(c3), picked(c4)],
    );

    assert_eq!(started, Ok(Outcome::Landed));
    assert!(!is_rebasing(&repository));
    assert_eq!(repository.summaries(4), ["C4", "C3", "C1", "C2"]);
}

#[test]
fn leaves_every_commit_as_it_was_where_the_list_is_as_it_opened() {
    let (repository, [_, c2, c3, c4]) = four_commits();
    let listed = list_from(&repository, c2).unwrap();

    let started = start_from(&repository, &listed, &[picked(c2), picked(c3), picked(c4)]);

    assert_eq!(started, Ok(Outcome::Landed));
    assert!(!is_rebasing(&repository));
    assert_eq!(repository.id_of("HEAD"), c4);
}

#[test]
fn stops_on_a_conflict() {
    let (repository, [base, kept, leaves, conflicts]) =
        conflicting_once_one_is_dropped("Conflicting");

    let started = start_over(
        &repository,
        base,
        &[picked(kept), dropped(leaves), picked(conflicts)],
    );

    assert_eq!(started, Ok(stopped_on(conflicts)));
    assert_eq!(repository.id_of("REBASE_HEAD"), conflicts);
}

#[test]
fn keeps_a_merge_that_is_its_base() {
    let repository = with_a_merge();
    let [merge, last] = ["HEAD~1", "HEAD"].map(|name| repository.id_of(name));

    start_over(&repository, merge, &[reworded(last, "C reworded")]).unwrap();

    let head = repository.commit_at("HEAD");
    assert_eq!(head.summary, "C reworded");
    assert_eq!(head.parents, [merge]);
}

#[test]
fn drops_a_commit_where_git_checks_for_missing_ones() {
    let (repository, [c1, c2, c3, c4]) = four_commits();
    repository.set_config(&[("rebase.missingCommitsCheck", "error")]);

    let started = start_over(&repository, c1, &[dropped(c2), picked(c3), picked(c4)]);

    assert_eq!(started, Ok(Outcome::Landed));
    assert_eq!(repository.summaries(4), ["C4", "C3", "C1"]);
}

/// Git runs whatever follows `exec` in the list, and what a commit says is up to whoever
/// wrote it.
#[test]
fn never_runs_what_the_window_sends_beside_a_commit() {
    let (repository, [_, _, c3, c4]) = four_commits();
    let sent: RebaseTodoAction = serde_json::from_value(serde_json::json!({
        "oid": c4,
        "action": "pick",
        "summary": "C4\n\nexec touch ran",
        "newMessage": null,
    }))
    .unwrap();

    start_over(&repository, c3, &[sent]).unwrap();

    assert!(!repository.repo_path().join("ran").exists());
}
