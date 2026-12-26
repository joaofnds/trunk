use std::path::Path;

use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::git;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::commits::ReviewCommit;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::{self, Store};
use trunk_review::thread_state::ThreadState;

use crate::review_follow::fixtures::clones::{behind_upstream, commit_at, same_second_pair};
use crate::review_follow::fixtures::comments::{comment_on, review_of, thread};
use crate::review_follow::fixtures::rechecks::follow;

fn add_members(store: &Store, review: &ReviewId, members: &[(CommitId, &str)]) {
    let members: Vec<_> = members
        .iter()
        .map(|&(oid, subject)| ReviewCommit {
            oid,
            subject: subject.to_owned(),
        })
        .collect();

    store
        .write(|tx| reviewdb::commits::seed(tx, review, &members))
        .unwrap();
}

fn members(store: &Store, review: &ReviewId) -> Vec<(CommitId, String)> {
    store
        .read(|conn| reviewdb::commits::list(conn, review))
        .unwrap()
        .into_iter()
        .map(|member| (member.oid, member.subject))
        .collect()
}

#[test]
fn a_commit_set_member_keeps_its_position_on_the_rewritten_copy_under_its_new_subject() {
    let ctx = same_second_pair();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let base = commit_at(&ctx, "HEAD~2");
    let written_on = commit_at(&ctx, "HEAD");
    comment_on(&store, &ctx, base, 1);
    let review = review_of(&store, &ctx);
    add_members(
        &store,
        &review,
        &[(written_on, "local adds four"), (base, "base")],
    );
    git(
        ctx.repo_path(),
        &["commit", "--quiet", "--amend", "-m", "local writes four"],
    );
    let reworded = commit_at(&ctx, "HEAD");

    follow(&store, &ctx);

    assert_eq!(
        members(&store, &review),
        [
            (reworded, "local writes four".to_string()),
            (base, "base".to_string())
        ]
    );
}

#[test]
fn a_commit_set_member_whose_copy_is_already_a_member_leaves_the_set() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let base = commit_at(&ctx, "HEAD~1");
    let written_on = commit_at(&ctx, "HEAD");
    comment_on(&store, &ctx, base, 1);
    let review = review_of(&store, &ctx);
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);
    let replayed = commit_at(&ctx, "HEAD");
    add_members(
        &store,
        &review,
        &[
            (written_on, "local adds four"),
            (replayed, "local adds four"),
        ],
    );

    follow(&store, &ctx);

    assert_eq!(
        members(&store, &review),
        [(replayed, "local adds four".to_string())]
    );
}

#[test]
fn a_fix_commit_names_the_rewritten_copy_of_the_commit_it_named() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let base = commit_at(&ctx, "HEAD~1");
    let fix = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, base, 1);
    store
        .write(|tx| {
            reviewdb::threads::set_state_at_commit(
                tx,
                &canonical,
                &id,
                ThreadState::Addressed,
                Channel::Agent,
                Some(fix),
                1_500,
            )
        })
        .unwrap();
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);
    let replayed = commit_at(&ctx, "HEAD");

    follow(&store, &ctx);

    let claimed = thread(&store, &ctx, &id).history.pop().unwrap();
    assert_eq!(claimed.commit, Some(replayed));
}

#[test]
fn a_rewrite_in_one_clone_leaves_another_clones_commit_set_alone() {
    let ctx = same_second_pair();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let [ours, theirs] = [canonical.as_path(), Path::new("/another/clone")].map(|repo| {
        let review = store
            .write(|tx| reviewdb::reviews::create(tx, repo, 1_000))
            .unwrap();
        add_members(&store, &review, &[(written_on, "local adds four")]);
        review
    });
    git(
        ctx.repo_path(),
        &["commit", "--quiet", "--amend", "-m", "local writes four"],
    );

    follow(&store, &ctx);

    assert_ne!(members(&store, &ours)[0].0, written_on);
    assert_eq!(
        members(&store, &theirs),
        [(written_on, "local adds four".to_string())]
    );
}
