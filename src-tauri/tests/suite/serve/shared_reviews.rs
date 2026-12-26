mod comments;
mod stores;

use serde_json::Value;
use serde_json::json;

use crate::serve::fixtures::answers::stdout;
use crate::serve::fixtures::answers::strings;
use crate::serve::fixtures::server::harness;
use crate::serve::fixtures::server::repository;
use comments::{a_sent_comment, comment, sorted_texts, threads_shown_by};

#[test]
fn trunk_review_on_the_same_machine_lists_a_comment_written_through_it() {
    let repository = repository();
    let harness = harness();
    let (_server, mut viewer) = harness.serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));

    comment(
        &mut viewer,
        &repository,
        "why notes and not a README section?",
    );
    let threads = threads_shown_by(&mut viewer, &repository);
    let review = threads[0]["review_id"].as_str().unwrap();
    let listed = stdout(&harness.trunk_review(repository.repo_path(), &["threads", review]));

    assert_eq!(
        strings(&threads, "text"),
        ["why notes and not a README section?"]
    );
    assert!(
        listed.contains("why notes and not a README section?"),
        "trunk review threads printed: {listed}"
    );
}

#[test]
fn pushes_reviews_changed_when_trunk_review_replies_and_then_lists_the_reply() {
    let repository = repository();
    let harness = harness();
    let thread = a_sent_comment(&harness, &repository);
    let (_server, mut viewer) = harness.serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));

    let replied = harness.trunk_review(
        repository.repo_path(),
        &["reply", &thread, "the README is for users"],
    );
    let pushed = viewer.event("reviews-changed");
    let threads = threads_shown_by(&mut viewer, &repository);

    assert!(replied.status.success(), "trunk review reply: {replied:?}");
    assert_eq!(pushed, Value::Null);
    assert_eq!(
        strings(&threads[0]["replies"], "text"),
        ["the README is for users"]
    );
}

mod a_debug_build_told_of_no_data_folder {
    use super::stores::assert_refused;
    use super::*;

    #[test]
    fn serves_none_of_the_users_reviews() {
        let harness = harness().with_no_data_folder_named();

        assert_refused(&harness.trunk(&["serve"]), &harness);
    }

    #[test]
    fn listens_for_no_viewer() {
        let harness = harness().with_no_data_folder_named();

        assert_refused(&harness.trunk(&["serve", "--port", "0"]), &harness);
    }

    #[test]
    fn lists_none_of_the_users_reviews() {
        let repository = repository();
        let harness = harness().with_no_data_folder_named();

        let refused = harness.trunk_review(repository.repo_path(), &["list"]);

        assert_refused(&refused, &harness);
    }
}

#[test]
fn two_servers_on_one_store_each_list_a_comment_written_through_the_other() {
    let repository = repository();
    let harness = harness();
    let (_first_server, mut first) = harness.serve();
    let (_second_server, mut second) = harness.serve();
    first.call("open_repo", json!({ "path": repository.path() }));
    second.call("open_repo", json!({ "path": repository.path() }));

    comment(&mut first, &repository, "written through the first");
    let listed_by_second = threads_shown_by(&mut second, &repository);
    comment(&mut second, &repository, "written through the second");
    let listed_by_first = threads_shown_by(&mut first, &repository);

    assert_eq!(
        sorted_texts(&listed_by_second),
        ["written through the first"]
    );
    assert_eq!(
        sorted_texts(&listed_by_first),
        ["written through the first", "written through the second"]
    );
}
