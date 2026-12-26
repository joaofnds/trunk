use trunk_git::test_repo::RemoteCommit;

use crate::common::context::TestContext;

pub(super) fn diverged_from_origin() -> TestContext {
    TestContext::builder()
        .with_file(".gitattributes", "a.txt merge=recorded\n")
        .with_file("a.txt", "one\ntwo\nthree\n")
        .with_commit("base")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_tracking("origin", "main")
        .with_remote_commit(RemoteCommit {
            remote: "origin".into(),
            branch: "main".into(),
            path: "a.txt".into(),
            content: "zero\none\ntwo\nthree\n".into(),
            message: "upstream adds zero".into(),
        })
        .with_file("a.txt", "one\ntwo\nthree\nfour\n")
        .with_commit("local adds four")
        .build()
}
