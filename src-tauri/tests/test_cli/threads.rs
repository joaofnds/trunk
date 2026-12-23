use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::Target;

use crate::common::context::TestContext;
use crate::fixtures::binary::trunk_review_in;
use crate::fixtures::store::{published_thread_id, seed_reviews};
use crate::fixtures::threads::{seed_anchored_thread, seed_current_file_thread};

#[test]
fn cli_threads_locates_a_current_file_thread_by_its_file() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    seed_current_file_thread(&ctx, &published, false);

    let out = trunk_review_in(ctx.repo_path(), &["threads", &published], ctx.data_dir());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("a.txt:1-1"),
        "the index must locate a current-file thread, not print 'no target':\n{stdout}",
    );

    let json = trunk_review_in(
        ctx.repo_path(),
        &["threads", &published, "--json"],
        ctx.data_dir(),
    );
    let json_out = String::from_utf8_lossy(&json.stdout);
    assert!(
        json_out.contains("content_pin") && json_out.contains("a.txt"),
        "and --json must carry the pin, since a reader tells a thread's shape by its fields:\n{json_out}",
    );
}

#[test]
fn cli_threads_marks_a_stale_thread_in_the_index() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    seed_current_file_thread(&ctx, &published, true);

    let out = trunk_review_in(ctx.repo_path(), &["threads", &published], ctx.data_dir());

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("(stale)"),
        "the index an agent scans must mark a stale thread, or it sends them to \
         lines the comment no longer describes; got {stdout:?}",
    );
}

#[test]
fn cli_threads_indexes_a_published_reviews_threads() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);
    let plain = published_thread_id(&ctx, &published);

    let out = trunk_review_in(ctx.repo_path(), &["threads", &published], ctx.data_dir());

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let anchored_line = stdout
        .lines()
        .find(|l| l.contains(&anchored))
        .unwrap_or_else(|| panic!("the anchored thread must be indexed, got {stdout:?}"));
    for expected in ["open", "a.txt:3-5", "please rename this"] {
        assert!(
            anchored_line.contains(expected),
            "the index line needs id, state, location and the comment's first line; missing {expected:?} in {anchored_line:?}",
        );
    }
    assert!(
        !anchored_line.contains("and mind the second line"),
        "one thread is one line, got {anchored_line:?}",
    );
    assert!(
        stdout.lines().any(|l| l.contains(&plain)),
        "every thread of the review is indexed, got {stdout:?}",
    );
}

/// The index carries one location spelling per thread shape, and an agent
/// reads the shape off that column: `file:start-end` anchored, the short oid
/// for a commit-level note, `no target` for neither.
#[test]
fn cli_threads_names_each_thread_shapes_location() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);
    let untargeted = published_thread_id(&ctx, &published);
    let commit_level = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        store
            .write(|tx| {
                threads::insert(
                    tx,
                    &published,
                    threads::NewThread {
                        text: "this commit needs a why".to_string(),
                        target: Target::Commit("abc123def4567890".to_string()),
                        cached_excerpt: None,
                        delivery: Delivery::Send,
                    },
                    800,
                )
            })
            .unwrap()
    };

    let out = trunk_review_in(ctx.repo_path(), &["threads", &published], ctx.data_dir());

    let stdout = String::from_utf8_lossy(&out.stdout);
    let line_for = |id: &str| {
        stdout
            .lines()
            .find(|l| l.contains(id))
            .unwrap_or_else(|| panic!("{id} must be indexed, got {stdout:?}"))
            .to_string()
    };
    assert!(line_for(&anchored).contains("a.txt:3-5"));
    let commit_line = line_for(&commit_level);
    assert!(
        commit_line.contains("abc123d") && !commit_line.contains("abc123def4567890"),
        "a commit-level thread shows the short oid, got {commit_line:?}",
    );
    assert!(line_for(&untargeted).contains("no target"));
}

#[test]
fn cli_threads_filters_by_state() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);
    let still_open = published_thread_id(&ctx, &published);
    trunk_review_in(ctx.repo_path(), &["address", &anchored], ctx.data_dir());

    let out = trunk_review_in(
        ctx.repo_path(),
        &["threads", &published, "--state", "addressed"],
        ctx.data_dir(),
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&anchored) && !stdout.contains(&still_open),
        "--state must keep only the threads in that state, got {stdout:?}",
    );
}

#[test]
fn cli_threads_answers_a_unsent_review_exactly_as_missing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (unsent, _) = seed_reviews(&ctx);

    let of_unsent = trunk_review_in(ctx.repo_path(), &["threads", &unsent], ctx.data_dir());
    let of_missing = trunk_review_in(ctx.repo_path(), &["threads", "ZZZZZZZZ"], ctx.data_dir());

    assert_eq!(
        of_unsent.status.code(),
        Some(1),
        "a served verb refusing a target exits 1, not the usage code 2; stderr: {}",
        String::from_utf8_lossy(&of_unsent.stderr),
    );
    assert_eq!(of_unsent.status.code(), of_missing.status.code());
    assert_eq!(
        String::from_utf8_lossy(&of_unsent.stderr).replace(&unsent, "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
        "an unsent review must be indistinguishable from a missing one",
    );
    assert!(of_unsent.stdout.is_empty(), "no partial write");
}
