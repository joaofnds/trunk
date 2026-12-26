use crate::content_pin::{ContentPin, Selection};
use crate::delivery::Delivery;
use crate::reviewdb::tests::fixtures::stored::shown_threads;
use crate::reviewdb::threads::NewThread;
use crate::submission::{CurrentFileComment, submit, submit_on_current_file};
use crate::target::{Scope, Target};

use crate::reviewdb::tests::fixtures::review_repo::ReviewRepo;
use crate::test_context::TestContext;

fn only_pin(repo: &ReviewRepo) -> ContentPin {
    let thread = repo.only_thread();
    thread.target.content_pin().cloned().expect("a content pin")
}

#[test]
fn a_current_file_thread_stores_its_pinned_block_and_ordinal() {
    let repo = ReviewRepo::over(TestContext::new_empty());
    let pin = ContentPin {
        file_path: "src/main.rs".into(),
        block: "fn main() {}".into(),
        ordinal: 1,
        start_line: 7,
        end_line: 7,
    };
    let thread = NewThread {
        text: "pin this".into(),
        target: Target::CurrentFile {
            pin: pin.clone(),
            scope: Scope::Lines,
        },
        cached_excerpt: Some("fn main() {}".into()),
        delivery: Delivery::Send,
    };

    submit(&repo.store, &repo.canonical, thread, 1_000).unwrap();

    let threads = shown_threads(&repo.store, &repo.canonical);
    assert_eq!(threads[0].thread.target.content_pin(), Some(&pin));
}

#[test]
fn pinning_a_line_range_captures_that_range_from_the_file() {
    let repo = ReviewRepo::holding("one\ntwo\nthree\nfour\n");

    repo.comment_on_current_lines(2, 3);

    assert_eq!(
        only_pin(&repo),
        ContentPin {
            file_path: "a.txt".into(),
            block: "two\nthree".into(),
            ordinal: 0,
            start_line: 2,
            end_line: 3,
        }
    );
}

#[test]
fn submitting_a_current_file_thread_stores_the_line_the_user_selected() {
    let repo = ReviewRepo::holding("one\ntwo\nthree\nfour\n");

    repo.comment_on_current_lines(2, 3);

    assert_eq!(repo.only_thread().resolved_start_line, Some(2));
}

#[test]
fn submitting_against_a_later_twin_stores_that_twins_line_and_ordinal() {
    let repo = ReviewRepo::holding("dup\nother\ndup\n");

    repo.comment_on_current_lines(3, 3);

    assert_eq!(repo.only_thread().resolved_start_line, Some(3));
    assert_eq!(only_pin(&repo).ordinal, 1);
}

#[test]
fn pinning_a_nested_file_keeps_its_full_path() {
    let repo = ReviewRepo::over(
        TestContext::builder()
            .with_file("nested/a.txt", "one\ntwo\nthree\n")
            .with_commit("c1")
            .build(),
    );
    let comment = CurrentFileComment {
        file_path: "nested/a.txt".to_string(),
        selection: Selection::Lines { start: 2, end: 2 },
        text: "look at this".to_string(),
        delivery: Delivery::Send,
    };

    submit_on_current_file(&repo.store, &repo.canonical, comment, 1_000).unwrap();

    let pin = only_pin(&repo);
    assert_eq!((&*pin.file_path, &*pin.block), ("nested/a.txt", "two"));
}

#[test]
fn a_current_file_thread_survives_a_restart_on_the_same_lines() {
    let repo = ReviewRepo::holding("one\ntwo\nthree\n");
    repo.comment_on_current_lines(2, 2);
    let written = only_pin(&repo);
    let ReviewRepo { ctx, store, .. } = repo;
    drop(store);

    let reopened = ReviewRepo::over(ctx);

    assert_eq!(only_pin(&reopened), written);
}
