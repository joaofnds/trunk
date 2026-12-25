use trunk_git::commit_id::CommitId;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::{self, reviews, threads};
use trunk_review::thread_state::ThreadState;

use crate::cli::fixtures::binary::{review_cli, trunk_review};
use crate::cli::fixtures::comments::{add_comment, comment};
use crate::cli::fixtures::store::{published_thread_id, repo_with_one_file, seed_reviews};
use crate::common::context::TestContext;

fn thread_state(ctx: &TestContext, review_id: &ReviewId, thread_id: &ThreadId) -> ThreadState {
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    store
        .read(|c| threads::list_for_review(c, review_id, Channel::Human))
        .unwrap()
        .into_iter()
        .find(|t| t.id == *thread_id)
        .unwrap()
        .state
}

fn named_commits(ctx: &TestContext, thread_id: &ThreadId) -> Vec<Option<CommitId>> {
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    store
        .read(|c| reviewdb::history::list_for_threads(c, std::slice::from_ref(thread_id)))
        .unwrap()
        .remove(thread_id)
        .unwrap_or_default()
        .into_iter()
        .map(|change| change.commit)
        .collect()
}

#[test]
fn cli_address_moves_open_to_addressed() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let out = review_cli(&ctx, &["address", thread_id.as_str()]);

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
    let ctx = repo_with_one_file();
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

    let out = review_cli(
        &ctx,
        &["address", thread_id.as_str(), "--commit", &head[..7]],
    );

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        named_commits(&ctx, &thread_id),
        vec![Some(head.parse().unwrap())]
    );
}

#[test]
fn cli_address_refuses_a_commit_the_repo_lacks_and_writes_nothing() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let out = review_cli(
        &ctx,
        &["address", thread_id.as_str(), "--commit", "0badc0de"],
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
        Vec::<Option<CommitId>>::new()
    );
}

#[test]
fn cli_illegal_transition_names_the_current_state_and_writes_nothing() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    review_cli(&ctx, &["address", thread_id.as_str()]);

    let second = review_cli(&ctx, &["address", thread_id.as_str()]);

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

/// Resolution is the human's, or an agent could settle a review.
mod the_cli_has_no_verb_that {
    use super::*;

    fn assert_no_verb(verb: &str) {
        let scratch = tempfile::TempDir::new().unwrap();

        let out = trunk_review(&[verb, "SOMEID"], scratch.path());

        assert_eq!(out.status.code(), Some(2));
    }

    #[test]
    fn marks_a_thread_done() {
        assert_no_verb("done");
    }

    #[test]
    fn dismisses_a_thread() {
        assert_no_verb("dismiss");
    }

    #[test]
    fn reopens_a_thread() {
        assert_no_verb("reopen");
    }
}

/// Criterion 2's CLI clause: any operation on one review leaves the others'
/// CLI-printed content unchanged, byte for byte.
#[test]
fn mutating_one_review_leaves_anothers_cli_output_byte_identical() {
    let ctx = repo_with_one_file();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published_a) = seed_reviews(&ctx);
    let published_b = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let b = store
            .write(|tx| reviews::create(tx, &canonical, Some("the other review"), 700))
            .unwrap();
        add_comment(&ctx, &b, comment("b's thread"), 800);
        b
    };
    let before = review_cli(&ctx, &["show", published_a.as_str()]);

    let b_thread = published_thread_id(&ctx, &published_b);
    review_cli(&ctx, &["reply", b_thread.as_str(), "mutating B"]);
    review_cli(&ctx, &["address", b_thread.as_str()]);

    let after = review_cli(&ctx, &["show", published_a.as_str()]);
    assert_eq!(
        String::from_utf8_lossy(&before.stdout),
        String::from_utf8_lossy(&after.stdout),
        "operations on review B must leave A's printed content byte-identical",
    );
}
