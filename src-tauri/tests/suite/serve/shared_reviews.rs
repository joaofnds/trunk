use serde_json::Value;
use serde_json::json;

use crate::common::context::TestContext;
use crate::common::serve::harness::ServeHarness;
use crate::common::serve::viewer::Viewer;
use crate::serve::fixtures::answers::head;
use crate::serve::fixtures::answers::stdout;
use crate::serve::fixtures::answers::strings;
use crate::serve::fixtures::server::harness;
use crate::serve::fixtures::server::repository;

fn comment(viewer: &mut Viewer, repository: &TestContext, text: &str) {
    let anchor = json!({
        "commit_oid": head(repository),
        "file_path": "notes.md",
        "source": "Diff",
        "side": "New",
        "start_line": 1,
        "end_line": 1,
    });
    viewer.call(
        "add_thread",
        json!({
            "path": repository.path(),
            "text": text,
            "anchor": anchor,
            "cachedExcerpt": "notes",
            "delivery": "send",
            "wholeFile": false,
        }),
    );
}

fn threads_shown_by(viewer: &mut Viewer, repository: &TestContext) -> Value {
    let reviews = viewer.call("read_reviews", json!({ "path": repository.path() }));

    reviews["active"]["threads"].clone()
}

fn a_sent_comment(harness: &ServeHarness, repository: &TestContext) -> String {
    let (mut server, mut viewer) = harness.serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    comment(
        &mut viewer,
        repository,
        "why notes and not a README section?",
    );
    let threads = threads_shown_by(&mut viewer, repository);
    viewer.close();
    server.exit();

    threads[0]["id"].as_str().unwrap().to_owned()
}

fn files_named(name: &str, under: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(under).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_named(name, &path));
        } else if path.file_name().is_some_and(|file| file == name) {
            found.push(path);
        }
    }
    found
}

fn sorted_texts(threads: &Value) -> Vec<&str> {
    let mut texts = strings(threads, "text");
    texts.sort_unstable();
    texts
}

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
    use std::process::Output;

    use super::*;

    fn assert_refused(refused: &Output, harness: &ServeHarness) {
        let said = String::from_utf8_lossy(&refused.stderr);

        assert_eq!(refused.status.code(), Some(1), "{said}");
        assert!(said.contains("Set TRUNK_DATA_DIR"), "{said}");
        assert_eq!(files_named("reviews.db", harness.home()).len(), 0);
    }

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
