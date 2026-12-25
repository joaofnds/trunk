use trunk_git::commit_id::CommitId;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::target::Target;

use crate::cli::fixtures::binary::review_cli;
use crate::cli::fixtures::comments::{add_comment, comment, comment_on};
use crate::cli::fixtures::output::{parts_missing_from, section_of};
use crate::cli::fixtures::store::{repo_with_one_file, seed_reviews};
use crate::cli::fixtures::threads::seed_anchored_thread;

#[test]
fn cli_thread_prints_the_chain_from_one_thread() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);

    let out = review_cli(&ctx, &["thread", anchored.as_str()]);

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let missing = parts_missing_from(
        &stdout,
        &[
            "a.txt:L3-L5",
            "after",
            "aaaaaaa",
            "EXCERPT_TOKEN line",
            "please rename this",
            "**Agent reply:**",
            "REPLY_TOKEN body",
            "State: open",
            "You can: reply, address",
        ],
    );
    assert_eq!(missing, Vec::<&str>::new(), "{stdout}");
}

/// The `thread` verb's whole reason for existing: an agent that reads one
/// thread sees exactly the section it would have read in the document.
#[test]
fn cli_thread_markdown_matches_the_documents_section() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);

    let one = review_cli(&ctx, &["thread", anchored.as_str()]);
    let doc = review_cli(&ctx, &["show", published.as_str()]);

    assert_eq!(
        one.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&one.stderr)
    );
    let one = String::from_utf8_lossy(&one.stdout);
    let doc = String::from_utf8_lossy(&doc.stdout);
    let section = section_of(&one);
    assert!(
        section.contains("EXCERPT_TOKEN line") && section.contains("REPLY_TOKEN body"),
        "the section must be the thread's whole content, got {section:?}",
    );
    assert!(
        doc.contains(section),
        "the thread's markdown must be the doc's section verbatim;\nsection: {section:?}\ndoc: {doc:?}",
    );
}

#[test]
fn cli_thread_answers_a_unsent_thread_exactly_as_missing() {
    let ctx = repo_with_one_file();
    let (unsent, _) = seed_reviews(&ctx);
    let unsent_thread = add_comment(
        &ctx,
        &unsent,
        NewThread {
            delivery: Delivery::Hold,
            ..comment("unpublished")
        },
        600,
    );

    let of_unsent = review_cli(&ctx, &["thread", unsent_thread.as_str()]);
    let of_missing = review_cli(&ctx, &["thread", "ZZZZZZZZ"]);

    assert_eq!(
        of_unsent.status.code(),
        Some(1),
        "a served verb refusing a target exits 1, not the usage code 2; stderr: {}",
        String::from_utf8_lossy(&of_unsent.stderr),
    );
    assert_eq!(of_unsent.status.code(), of_missing.status.code());
    assert_eq!(
        String::from_utf8_lossy(&of_unsent.stderr).replace(unsent_thread.as_str(), "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
        "an unpublished review's thread must not leak through the thread verb",
    );
    assert!(of_unsent.stdout.is_empty(), "no partial write");
}

/// Every other markdown `thread` test seeds an anchored thread, so the other
/// two shapes reach the verb only through `--json`. A commit-level or
/// no-target thread losing its comment body would print a heading and a
/// trailer with nothing between them, and no test would notice.
mod cli_thread_prints_the_comment_of {
    use trunk_review::reviewdb::threads::NewThread;

    use super::*;

    fn prints_its_text(comment: NewThread) {
        let ctx = repo_with_one_file();
        let (_, published) = seed_reviews(&ctx);
        let text = comment.text.clone();
        let thread = add_comment(&ctx, &published, comment, 960);

        let out = review_cli(&ctx, &["thread", thread.as_str()]);

        let stdout = String::from_utf8_lossy(&out.stdout);
        let section = section_of(&stdout);
        assert!(
            section.contains("**Reviewer:**") && section.contains(&text),
            "the section must carry its comment, got {section:?}",
        );
    }

    #[test]
    fn a_commit_level_thread() {
        let commit = Target::Commit(CommitId::repeating('b'));
        prints_its_text(comment_on("COMMIT_LEVEL_BODY", commit));
    }

    #[test]
    fn a_thread_with_no_target() {
        prints_its_text(comment("NO_TARGET_BODY"));
    }
}
