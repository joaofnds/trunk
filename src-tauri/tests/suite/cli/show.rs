use trunk_review::reviewdb::threads::NewThread;

use crate::cli::fixtures::binary::{review_cli, trunk_review_in};
use crate::cli::fixtures::comments::{add_comment, comment, comment_on, lines_of, on_lines};
use crate::cli::fixtures::output::parts_missing_from;
use crate::cli::fixtures::store::{repo_with_one_file, seed_reviews};
use crate::cli::fixtures::threads::{mark_stale, seed_current_file_thread};
use crate::common::context::TestContext;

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
        String::from_utf8_lossy(&from_subdir.stdout).contains(published.as_str()),
        "discovery from a subdirectory must land on the app's repo key",
    );

    let link = tempfile::TempDir::new().unwrap();
    let link_path = link.path().join("repo-link");
    std::os::unix::fs::symlink(ctx.repo_path(), &link_path).unwrap();
    let via_symlink = review_cli(&ctx, &["list", "--repo", link_path.to_str().unwrap()]);
    assert!(
        String::from_utf8_lossy(&via_symlink.stdout).contains(published.as_str()),
        "a symlinked --repo must canonicalize onto the app's repo key",
    );
}

#[test]
fn cli_show_prints_threads_states_and_excerpts() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    add_comment(
        &ctx,
        &published,
        NewThread {
            cached_excerpt: Some("EXCERPT_TOKEN line".to_string()),
            ..comment_on("please rename this", on_lines(lines_of("a.txt", 1..=1)))
        },
        500,
    );

    let out = review_cli(&ctx, &["show", published.as_str()]);

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        parts_missing_from(
            &stdout,
            &["please rename this", "EXCERPT_TOKEN line", "open", "a note"]
        ),
        Vec::<&str>::new(),
        "{stdout}"
    );
}

#[test]
fn cli_show_names_the_file_of_a_current_file_thread() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    seed_current_file_thread(&ctx, &published);

    let out = review_cli(&ctx, &["show", published.as_str()]);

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
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let thread = seed_current_file_thread(&ctx, &published);
    mark_stale(&ctx, &thread);

    let out = review_cli(&ctx, &["show", published.as_str()]);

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
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    add_comment(&ctx, &published, comment("LATE_THREAD_TOKEN"), 9_000);

    let out = review_cli(&ctx, &["show", published.as_str()]);

    assert!(
        String::from_utf8_lossy(&out.stdout).contains("LATE_THREAD_TOKEN"),
        "a thread born into a published review is immediately CLI-visible",
    );
}

#[test]
fn cli_show_answers_a_unsent_review_exactly_as_missing() {
    let ctx = repo_with_one_file();
    let (unsent, _) = seed_reviews(&ctx);

    let of_unsent = review_cli(&ctx, &["show", unsent.as_str()]);
    let of_missing = review_cli(&ctx, &["show", "ZZZZZZZZ"]);

    assert_eq!(
        of_unsent.status.code(),
        of_missing.status.code(),
        "same exit code",
    );
    assert_ne!(of_unsent.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&of_unsent.stderr).replace(unsent.as_str(), "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
        "an unsent review must be indistinguishable from a missing one",
    );
    assert!(
        of_unsent.stdout.is_empty(),
        "no partial write on the error path",
    );
}
