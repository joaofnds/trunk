use git2::Signature;

use crate::commit_id::CommitId;
use crate::test_repo::TestRepository;

/// `C1` to `C4`, each adding a file of its own, and their ids, the oldest first.
pub(in super::super) fn four_commits() -> (TestRepository, [CommitId; 4]) {
    linear([
        ("c1.txt", "one", "C1"),
        ("c2.txt", "two", "C2"),
        ("c3.txt", "three", "C3"),
        ("c4.txt", "four", "C4"),
    ])
}

/// One commit for each path, content and message, and their ids, the oldest first.
pub(in super::super) fn linear<const N: usize>(
    commits: [(&str, &str, &str); N],
) -> (TestRepository, [CommitId; N]) {
    let mut builder = TestRepository::builder();
    for (path, content, message) in commits {
        builder.with_file(path, content).with_commit(message);
    }
    let repository = builder.build();
    let ids = std::array::from_fn(|at| repository.id_of(&format!("HEAD~{}", N - 1 - at)));

    (repository, ids)
}

/// `A` and `B`, then `S` merged from `side`, then `C`.
pub(in super::super) fn with_a_merge() -> TestRepository {
    TestRepository::builder()
        .with_file("a.txt", "a")
        .with_commit("A")
        .with_file("b.txt", "b")
        .with_commit("B")
        .with_branch("side")
        .checkout("side")
        .with_file("s.txt", "s")
        .with_commit("S")
        .checkout("main")
        .merge("side")
        .with_file("c.txt", "c")
        .with_commit("C")
        .build()
}

/// Rewrites HEAD as `committer` would by amending it, which leaves its author as it was.
pub(in super::super) fn amend_as(repository: &TestRepository, committer: &Signature<'_>) {
    let repo = repository.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    head.amend(Some("HEAD"), None, Some(committer), None, None, None)
        .unwrap();
}
