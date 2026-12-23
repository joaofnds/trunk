use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, reviews, threads};
use trunk_review::target::Target;
use trunk_review::thread_state::ThreadState;

use crate::common::context::TestContext;
use crate::fixtures::binary::{trunk_review, trunk_review_in};
use crate::fixtures::store::{published_thread_id, seed_reviews};

fn thread_state(ctx: &TestContext, review_id: &str, thread_id: &str) -> ThreadState {
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    store
        .read(|c| threads::list_for_review(c, review_id, Channel::Human))
        .unwrap()
        .into_iter()
        .find(|t| t.id == thread_id)
        .unwrap()
        .state
}

fn named_commits(ctx: &TestContext, thread_id: &str) -> Vec<Option<String>> {
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    store
        .read(|c| reviewdb::history::list_for_threads(c, &[thread_id.to_string()]))
        .unwrap()
        .remove(thread_id)
        .unwrap_or_default()
        .into_iter()
        .map(|change| change.commit)
        .collect()
}

#[test]
fn cli_address_moves_open_to_addressed() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let out = trunk_review_in(ctx.repo_path(), &["address", &thread_id], ctx.data_dir());

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        thread_state(&ctx, &published, &thread_id),
        ThreadState::Addressed,
    );
}

#[test]
fn cli_address_keeps_the_commit_it_names_as_the_fix() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let head = ctx
        .repo()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();

    let out = trunk_review_in(
        ctx.repo_path(),
        &["address", &thread_id, "--commit", &head[..7]],
        ctx.data_dir(),
    );

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(named_commits(&ctx, &thread_id), vec![Some(head)]);
}

#[test]
fn cli_address_refuses_a_commit_the_repo_lacks_and_writes_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let out = trunk_review_in(
        ctx.repo_path(),
        &["address", &thread_id, "--commit", "0badc0de"],
        ctx.data_dir(),
    );

    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("0badc0de"),
        "the error must name the commit, got {:?}",
        String::from_utf8_lossy(&out.stderr),
    );
    assert_eq!(
        thread_state(&ctx, &published, &thread_id),
        ThreadState::Open
    );
    assert_eq!(
        named_commits(&ctx, &thread_id),
        Vec::<Option<String>>::new()
    );
}

#[test]
fn cli_illegal_transition_names_the_current_state_and_writes_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    trunk_review_in(ctx.repo_path(), &["address", &thread_id], ctx.data_dir());

    let second = trunk_review_in(ctx.repo_path(), &["address", &thread_id], ctx.data_dir());

    assert_eq!(second.status.code(), Some(1), "a second claim must fail");
    assert!(
        String::from_utf8_lossy(&second.stderr).contains("addressed"),
        "the error must name the CURRENT state, got {:?}",
        String::from_utf8_lossy(&second.stderr),
    );
    assert!(second.stdout.is_empty(), "no partial write");
    assert_eq!(
        thread_state(&ctx, &published, &thread_id),
        ThreadState::Addressed,
        "the failed claim must change nothing",
    );
}

#[test]
fn cli_has_no_verb_for_done_or_reopen() {
    let scratch = tempfile::TempDir::new().unwrap();

    for verb in ["done", "dismiss", "reopen"] {
        let out = trunk_review(&[verb, "SOMEID"], scratch.path());
        assert_eq!(
            out.status.code(),
            Some(2),
            "`{verb}` must not exist: resolution is the human's, or an agent could settle a review",
        );
    }
}

/// Criterion 2's CLI clause: any operation on one review leaves the others'
/// CLI-printed content unchanged, byte for byte.
#[test]
fn mutating_one_review_leaves_anothers_cli_output_byte_identical() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published_a) = seed_reviews(&ctx);
    let published_b = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let b = store
            .write(|tx| reviews::create(tx, &canonical, Some("the other review"), 700))
            .unwrap();
        store
            .write(|tx| {
                threads::insert(
                    tx,
                    &b,
                    threads::NewThread {
                        text: "b's thread".to_string(),
                        target: Target::None,
                        cached_excerpt: None,
                        delivery: Delivery::Send,
                    },
                    800,
                )
            })
            .unwrap();
        b
    };
    let before = trunk_review_in(ctx.repo_path(), &["show", &published_a], ctx.data_dir());

    let b_thread = published_thread_id(&ctx, &published_b);
    trunk_review_in(
        ctx.repo_path(),
        &["reply", &b_thread, "mutating B"],
        ctx.data_dir(),
    );
    trunk_review_in(ctx.repo_path(), &["address", &b_thread], ctx.data_dir());

    let after = trunk_review_in(ctx.repo_path(), &["show", &published_a], ctx.data_dir());
    assert_eq!(
        String::from_utf8_lossy(&before.stdout),
        String::from_utf8_lossy(&after.stdout),
        "operations on review B must leave A's printed content byte-identical",
    );
}
