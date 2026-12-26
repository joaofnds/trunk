use trunk_git::test_repo::git;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::submit;
use trunk_review::target::Target;

use crate::common::rendered_threads::rendered_threads;
use crate::review_follow::fixtures::clones::{behind_upstream, commit_at, same_second_pair};
use crate::review_follow::fixtures::comments::{comment_on, review_of, thread};
use crate::review_follow::fixtures::rechecks::follow;

#[test]
fn a_reworded_commit_takes_its_threads_by_its_unchanged_changes() {
    let ctx = same_second_pair();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    git(
        ctx.repo_path(),
        &["commit", "--quiet", "--amend", "-m", "local writes four"],
    );
    let reworded = commit_at(&ctx, "HEAD");

    follow(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    assert_eq!(followed.anchor.unwrap().commit_oid, reworded);
    assert!(!followed.stale);
}

#[test]
fn an_amended_commit_kept_in_another_encoding_takes_its_threads() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    std::fs::write(ctx.repo_path().join("subject"), b"caf\xe9 adds four").unwrap();
    let latin_1 = ["-c", "i18n.commitEncoding=ISO-8859-1", "commit", "--quiet"];
    let amend = [&latin_1[..], &["--amend", "--all"]].concat();
    git(
        ctx.repo_path(),
        &[&amend[..], &["--file", "subject"]].concat(),
    );
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    std::fs::write(ctx.repo_path().join("a.txt"), "one\ntwo\nthree\n4\n").unwrap();
    git(ctx.repo_path(), &[&amend[..], &["--no-edit"]].concat());
    let amended = commit_at(&ctx, "HEAD");

    follow(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    assert_eq!(followed.anchor.unwrap().commit_oid, amended);
}

#[test]
fn a_commit_note_follows_its_commit() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let request = NewThread {
        text: "split this commit".to_string(),
        target: Target::Commit(written_on),
        cached_excerpt: None,
        delivery: Delivery::Send,
    };
    let id = submit(&store, &canonical, request, 1_000).unwrap();
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);
    let replayed = commit_at(&ctx, "HEAD");

    follow(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    assert_eq!(followed.commit_oid, Some(replayed));
    assert!(!followed.stale);
}

#[test]
fn a_followed_thread_lists_its_follow_for_its_timeline() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);
    let replayed = commit_at(&ctx, "HEAD");

    follow(&store, &ctx);

    assert_eq!(
        thread(&store, &ctx, &id).follows,
        vec![reviewdb::follows::Followed {
            from: written_on,
            to: replayed,
            created_at: 2_000,
        }]
    );
}

#[test]
fn a_thread_in_an_archived_review_follows_its_commit() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    let archived = review_of(&store, &ctx);
    store
        .write(|tx| reviewdb::reviews::archive(tx, &canonical, &archived, 1_500))
        .unwrap();
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);

    let moved = follow(&store, &ctx);

    let followed = rendered_threads(&store, &canonical, Some(&archived))
        .unwrap()
        .into_iter()
        .find(|thread| thread.id == id)
        .unwrap();
    assert_eq!(moved, 1);
    assert_eq!(followed.anchor.unwrap().commit_oid, commit_at(&ctx, "HEAD"));
}
