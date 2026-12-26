use crate::content_pin::{ContentPin, Selection};
use crate::target::{Scope, Target};
use crate::test_context::TestContext;
use crate::test_review::{Comment, ReviewRepo};

#[test]
fn a_current_file_thread_stores_its_pinned_block_and_ordinal() {
    let repo = ReviewRepo::empty();
    let pin = ContentPin {
        file_path: "src/main.rs".into(),
        block: "fn main() {}".into(),
        ordinal: 1,
        start_line: 7,
        end_line: 7,
    };
    let comment = Comment::saying("pin this").on(Target::CurrentFile {
        pin: pin.clone(),
        scope: Scope::Lines,
    });

    repo.submit(comment, 1_000);

    assert_eq!(repo.only_pin(), pin);
}

#[test]
fn a_pin_on_a_line_range_captures_that_range_from_the_file() {
    let repo = ReviewRepo::holding("one\ntwo\nthree\nfour\n");

    repo.comment_on_current_lines(2, 3);

    assert_eq!(
        repo.only_pin(),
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
fn a_thread_stores_the_line_the_user_selected() {
    let repo = ReviewRepo::holding("one\ntwo\nthree\nfour\n");

    repo.comment_on_current_lines(2, 3);

    assert_eq!(repo.only_thread().resolved_start_line, Some(2));
}

#[test]
fn a_thread_on_a_later_twin_stores_that_twins_line_and_ordinal() {
    let repo = ReviewRepo::holding("dup\nother\ndup\n");

    repo.comment_on_current_lines(3, 3);

    assert_eq!(repo.only_thread().resolved_start_line, Some(3));
    assert_eq!(repo.only_pin().ordinal, 1);
}

#[test]
fn a_pin_on_a_nested_file_keeps_its_full_path() {
    let repo = ReviewRepo::over(
        TestContext::builder()
            .with_file("nested/a.txt", "one\ntwo\nthree\n")
            .with_commit("c1")
            .build(),
    );

    repo.comment_on_current_file("nested/a.txt", Selection::Lines { start: 2, end: 2 })
        .unwrap();

    let pin = repo.only_pin();
    assert_eq!((&*pin.file_path, &*pin.block), ("nested/a.txt", "two"));
}

#[test]
fn a_current_file_thread_survives_a_restart_on_the_same_lines() {
    let repo = ReviewRepo::holding("one\ntwo\nthree\n");
    repo.comment_on_current_lines(2, 2);
    let written = repo.only_pin();

    let reopened = repo.reopened();

    assert_eq!(reopened.only_pin(), written);
}
