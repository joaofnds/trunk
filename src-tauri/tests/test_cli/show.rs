use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::{Scope, Target};

use crate::common::context::TestContext;
use crate::fixtures::binary::trunk_review_in;
use crate::fixtures::store::seed_reviews;
use crate::fixtures::threads::seed_current_file_thread;

#[test]
fn discovery_from_a_subdirectory_and_a_symlink_matches_the_app() {
    let ctx = TestContext::builder()
        .with_file("nested/deep.txt", "content")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);

    let subdir = ctx.repo_path().join("nested");
    let from_subdir = trunk_review_in(&subdir, &["list"], ctx.data_dir());
    assert!(
        String::from_utf8_lossy(&from_subdir.stdout).contains(&published),
        "discovery from a subdirectory must land on the app's repo key",
    );

    let link = tempfile::TempDir::new().unwrap();
    let link_path = link.path().join("repo-link");
    std::os::unix::fs::symlink(ctx.repo_path(), &link_path).unwrap();
    let via_symlink = trunk_review_in(
        ctx.repo_path(),
        &["list", "--repo", link_path.to_str().unwrap()],
        ctx.data_dir(),
    );
    assert!(
        String::from_utf8_lossy(&via_symlink.stdout).contains(&published),
        "a symlinked --repo must canonicalize onto the app's repo key",
    );
}

#[test]
fn cli_show_prints_threads_states_and_excerpts() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        store
            .write(|tx| {
                threads::insert(
                    tx,
                    &published,
                    threads::NewThread {
                        text: "please rename this".to_string(),
                        target: Target::Diff {
                            anchor: trunk_review::anchor::Anchor {
                                commit_oid: "abc123def456".to_string(),
                                file_path: "a.txt".to_string(),
                                source: trunk_review::anchor::Source::Diff,
                                side: trunk_review::anchor::Side::New,
                                start_line: 1,
                                end_line: 1,
                            },
                            scope: Scope::Lines,
                        },
                        cached_excerpt: Some("EXCERPT_TOKEN line".to_string()),
                        delivery: Delivery::Send,
                    },
                    500,
                )
            })
            .unwrap();
    }

    let out = trunk_review_in(ctx.repo_path(), &["show", &published], ctx.data_dir());

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    for expected in ["please rename this", "EXCERPT_TOKEN line", "open", "a note"] {
        assert!(
            stdout.contains(expected),
            "show must print threads, states and excerpts; missing {expected:?} in {stdout:?}",
        );
    }
}

#[test]
fn cli_show_names_the_file_of_a_current_file_thread() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    seed_current_file_thread(&ctx, &published, false);

    let out = trunk_review_in(ctx.repo_path(), &["show", &published], ctx.data_dir());

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("a.txt:L1-L1"),
        "an agent reading the review must be told which file the comment is about:\n{stdout}",
    );
    assert!(
        stdout.contains("one"),
        "and must see the code it was written against:\n{stdout}",
    );
}

#[test]
fn cli_show_prints_stale_markers() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        store
            .write(|tx| {
                let id = threads::insert(
                    tx,
                    &published,
                    threads::NewThread {
                        text: "this code has moved on".to_string(),
                        target: Target::Diff {
                            anchor: trunk_review::anchor::Anchor {
                                commit_oid: "abc123def456".to_string(),
                                file_path: "a.txt".to_string(),
                                source: trunk_review::anchor::Source::Diff,
                                side: trunk_review::anchor::Side::New,
                                start_line: 1,
                                end_line: 1,
                            },
                            scope: Scope::Lines,
                        },
                        cached_excerpt: Some("one".to_string()),
                        delivery: Delivery::Send,
                    },
                    500,
                )?;
                tx.execute("UPDATE threads SET stale = 1 WHERE id = ?1", [&id])
                    .unwrap();
                Ok(())
            })
            .unwrap();
    }

    let out = trunk_review_in(ctx.repo_path(), &["show", &published], ctx.data_dir());

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout
            .lines()
            .any(|line| line.starts_with('#') && line.ends_with(" (stale)")),
        "the full review print must mark a stale thread's heading; got {stdout:?}",
    );
}

#[test]
fn a_thread_added_after_publish_shows_in_cli_show() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        store
            .write(|tx| {
                threads::insert(
                    tx,
                    &published,
                    threads::NewThread {
                        text: "LATE_THREAD_TOKEN".to_string(),
                        target: Target::None,
                        cached_excerpt: None,
                        delivery: Delivery::Send,
                    },
                    9_000,
                )
            })
            .unwrap();
    }

    let out = trunk_review_in(ctx.repo_path(), &["show", &published], ctx.data_dir());

    assert!(
        String::from_utf8_lossy(&out.stdout).contains("LATE_THREAD_TOKEN"),
        "a thread born into a published review is immediately CLI-visible",
    );
}

#[test]
fn cli_show_answers_a_unsent_review_exactly_as_missing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (unsent, _) = seed_reviews(&ctx);

    let of_unsent = trunk_review_in(ctx.repo_path(), &["show", &unsent], ctx.data_dir());
    let of_missing = trunk_review_in(ctx.repo_path(), &["show", "ZZZZZZZZ"], ctx.data_dir());

    assert_eq!(
        of_unsent.status.code(),
        of_missing.status.code(),
        "same exit code",
    );
    assert_ne!(of_unsent.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&of_unsent.stderr).replace(&unsent, "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
        "an unsent review must be indistinguishable from a missing one",
    );
    assert!(
        of_unsent.stdout.is_empty(),
        "no partial write on the error path",
    );
}
