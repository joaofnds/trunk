use trunk_review::channel::Channel;
use trunk_review::reviewdb::{self, threads};
use trunk_review::thread_state::ThreadState;

use crate::common::context::TestContext;
use crate::fixtures::binary::trunk_review_in;
use crate::fixtures::store::{published_thread_id, seed_reviews};

fn list_line(ctx: &TestContext, review: &str) -> String {
    let out = trunk_review_in(ctx.repo_path(), &["list"], ctx.data_dir());
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|line| line.contains(review))
        .unwrap_or_else(|| panic!("{review} is not listed"))
        .to_string()
}

#[test]
fn cli_lists_only_published_reviews() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (unsent, published) = seed_reviews(&ctx);

    let out = trunk_review_in(ctx.repo_path(), &["list"], ctx.data_dir());

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&format!("{published} open ")) && stdout.contains("ready for reading"),
        "the published review must be listed with state and title, got {stdout:?}",
    );
    assert!(
        !stdout.contains(&unsent) && !stdout.contains("draft in progress"),
        "an unsent review must not leak through the CLI, got {stdout:?}",
    );
}

#[test]
fn cli_list_says_settled_once_every_sent_thread_is_resolved() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(&ctx);
    let note = published_thread_id(&ctx, &published);
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| {
            threads::set_state(
                tx,
                &canonical,
                &note,
                ThreadState::Done,
                Channel::Human,
                400,
            )
        })
        .unwrap();

    let line = list_line(&ctx, &published);

    assert!(line.contains(&format!("{published} settled ")), "{line}");
}

#[test]
fn cli_list_says_stale_once_every_unresolved_thread_points_at_code_that_is_gone() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    let note = published_thread_id(&ctx, &published);
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| {
            tx.execute("UPDATE threads SET stale = 1 WHERE id = ?1", [&note])
                .unwrap();
            Ok(())
        })
        .unwrap();

    let line = list_line(&ctx, &published);

    assert!(line.contains(&format!("{published} stale ")), "{line}");
}
