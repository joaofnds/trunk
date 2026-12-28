use super::*;
use crate::test_repo::histories::{feature_ahead, feature_changing_a_and_b};
use crate::test_repo::stage;

#[test]
fn an_unstaged_edit_stays_unstaged() {
    let repository = feature_changing_a_and_b();
    repository.write("c", "edit");

    create(&repository.repo(), "topic", None, REFUSING_EDITS).unwrap();

    repository.assert_head_at("topic");
    repository.assert_file_content("c", "edit");
    repository.assert_file_unstaged("c");
}

#[test]
fn a_staged_edit_stays_staged() {
    let repository = feature_changing_a_and_b();
    stage(&repository.repo(), &[("c", "edit")]);

    create(&repository.repo(), "topic", None, REFUSING_EDITS).unwrap();

    repository.assert_head_at("topic");
    repository.assert_file_staged("c");
}

#[test]
fn another_commits_files_are_written_around_an_edit_they_do_not_touch() {
    let repository = feature_changing_a_and_b();
    let feature = repository.id_of("feature");
    repository.write("c", "edit");

    create(&repository.repo(), "topic", Some(feature), REFUSING_EDITS).unwrap();

    repository.assert_head_at("topic");
    repository.assert_file_content("a", "feature");
    repository.assert_file_content("b", "feature");
    repository.assert_file_content("c", "edit");
}

#[test]
fn an_edit_the_commit_would_overwrite_stops_it_and_no_branch_is_made() {
    let repository = feature_changing_a_and_b();
    let feature = repository.id_of("feature");
    repository.write("a", "edit");

    let refused = create(&repository.repo(), "topic", Some(feature), REFUSING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::DirtyWorkdir);
    repository.assert_branch_not_exists("topic");
    repository.assert_head_at("main");
    repository.assert_file_content("a", "edit");
    repository.assert_file_content("b", "base");
}

#[test]
fn an_untracked_file_the_commit_would_overwrite_stops_it_and_no_branch_is_made() {
    let repository = feature_ahead();
    let feature = repository.id_of("feature");
    repository.write("feature.txt", "untracked");

    let refused = create(&repository.repo(), "topic", Some(feature), REFUSING_EDITS).unwrap_err();

    assert_eq!(refused.code, Code::UntrackedInTheWay);
    repository.assert_branch_not_exists("topic");
    repository.assert_head_at("main");
    repository.assert_file_content("feature.txt", "untracked");
}
