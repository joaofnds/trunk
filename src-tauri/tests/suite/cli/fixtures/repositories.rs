use trunk_git::commit_id::CommitId;
use trunk_review::anchor::Anchor;
use trunk_review::test_review::lines_of;

use crate::common::context::TestContext;

pub(crate) fn repo_with_one_file() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build()
}

pub(crate) fn bare_repository() -> TestContext {
    let dir = tempfile::tempdir().unwrap();
    git2::Repository::init_bare(dir.path()).unwrap();

    TestContext::from(dir)
}

pub(crate) fn comment_in_the_window(context: &TestContext) {
    let anchor = Anchor {
        commit_oid: CommitId::repeating('a'),
        lines: lines_of("a.txt", 1..=1),
    };

    context
        .review()
        .add_thread("a note", &anchor, "+one")
        .unwrap();
}
