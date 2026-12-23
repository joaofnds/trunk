use trunk_lib::commands::review::rendered_threads;
use trunk_review::content_pin::Selection;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::{CurrentFileComment, submit, submit_on_current_file};
use trunk_review::target::{Scope, Target};

use crate::common::context::TestContext;
use crate::fixtures::stored::only_thread;

/// A current-file thread anchors to the file's content, so what it stores is
/// the block the user selected and which occurrence of it they picked. There is
/// no commit: the file is read from the working tree.
#[test]
fn a_current_file_thread_stores_its_pinned_block_and_ordinal() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let id = submit(
        &store,
        &canonical,
        NewThread {
            text: "pin this".into(),
            target: Target::CurrentFile {
                pin: trunk_review::content_pin::ContentPin {
                    file_path: "src/main.rs".into(),
                    block: "fn main() {}".into(),
                    ordinal: 1,
                    start_line: 7,
                    end_line: 7,
                },
                scope: Scope::Lines,
            },
            cached_excerpt: Some("fn main() {}".into()),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();
    let thread = threads.iter().find(|t| t.id == id).expect("the thread");
    assert_eq!(
        thread
            .content_pin
            .as_ref()
            .map(|p| (p.block.as_str(), p.ordinal)),
        Some(("fn main() {}", 1)),
        "the pinned block and the occurrence the user picked must both survive the round trip",
    );
}

/// The pin's block is taken from the file itself at submit time, not from
/// whatever the frontend sends: the two must agree, and only one of them has
/// the bytes.
#[test]
fn pinning_a_line_range_captures_that_range_from_the_file() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\nfour\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 2, end: 3 },
            text: "look at this".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    let thread = only_thread(&store, &canonical);
    let pin = thread.target.content_pin().expect("a content pin");
    assert_eq!(pin.block, "two\nthree");
    assert_eq!(
        (pin.start_line, pin.end_line, pin.ordinal),
        (2, 3, 0),
        "the range the user picked, and the first occurrence of that block",
    );
}

/// The submit is handed the line the user selected, so storing it at insert is
/// what lets the comment render inline immediately, instead of waiting for the
/// next repository change to run a stale pass.
#[test]
fn submitting_a_current_file_thread_stores_the_line_the_user_selected() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\nfour\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 2, end: 3 },
            text: "look at this".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    assert_eq!(
        only_thread(&store, &canonical).resolved_start_line,
        Some(2),
        "the user selected line 2 and the insert must persist it",
    );
}

/// The stored line must be the occurrence the user picked, not the first twin.
/// `content_pin::of_lines` echoes the requested start back and searches only to mint the
/// ordinal, so a file with an earlier identical block is what separates "we
/// stored the selection" from "we stored whatever the search found first".
#[test]
fn submitting_against_a_later_twin_stores_that_twins_line() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "dup\nother\ndup\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 3, end: 3 },
            text: "look at this".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    let thread = only_thread(&store, &canonical);

    assert_eq!(
        (
            thread.resolved_start_line,
            thread.target.content_pin().map(|p| p.ordinal)
        ),
        (Some(3), Some(1)),
        "the second occurrence, at line 3, not the first at line 1",
    );
}

#[test]
fn pinning_a_nested_file_keeps_its_full_path() {
    let ctx = TestContext::builder()
        .with_file("nested/a.txt", "one\ntwo\nthree\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "nested/a.txt".to_string(),
            selection: Selection::Lines { start: 2, end: 2 },
            text: "look at this".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    let thread = only_thread(&store, &canonical);
    let pin = thread.target.content_pin().expect("a content pin");
    assert_eq!(pin.file_path, "nested/a.txt");
    assert_eq!(pin.block, "two");
}

/// The ordinal must name the occurrence the user actually selected, not the
/// first one in the file, or the thread renders against the wrong twin.
#[test]
fn pinning_a_later_twin_records_its_own_ordinal() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "dup\nother\ndup\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 3, end: 3 },
            text: "this one".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    let pin = only_thread(&store, &canonical)
        .target
        .content_pin()
        .cloned()
        .expect("a content pin");
    assert_eq!(
        pin.ordinal, 1,
        "the third line is the second occurrence of 'dup'",
    );
}

#[test]
fn a_current_file_thread_survives_a_restart_on_the_same_lines() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        submit_on_current_file(
            &store,
            &canonical,
            CurrentFileComment {
                file_path: "a.txt".to_string(),
                selection: Selection::Lines { start: 2, end: 2 },
                text: "look".to_string(),
                delivery: Delivery::Send,
            },
            1_000,
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let pin = only_thread(&store, &canonical)
        .target
        .content_pin()
        .cloned()
        .expect("the pin survives the reopen");
    assert_eq!(
        (pin.block.as_str(), pin.start_line, pin.end_line),
        ("two", 2, 2),
        "a restart must find the thread on the lines it was written against",
    );
}
