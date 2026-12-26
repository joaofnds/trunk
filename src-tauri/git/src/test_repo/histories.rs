#[cfg(unix)]
use super::git;
use super::{TestRepository, mark_intent_to_add, stage};
use crate::commit_id::CommitId;

pub(crate) fn one_commit() -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build()
}

/// As [`one_commit`], with `name` in the working tree and git knowing it by name alone.
pub(crate) fn with_a_file_marked_intent_to_add(name: &str) -> TestRepository {
    let repository = one_commit();
    repository.write(name, "new");
    mark_intent_to_add(&repository.repo(), name);

    repository
}

/// `file.txt` in the first commit and `second.txt` in the second, the one HEAD is on.
pub(crate) struct TwoCommits {
    pub(crate) repository: TestRepository,
    pub(crate) first: CommitId,
    pub(crate) second: CommitId,
}

pub(crate) fn two_commits() -> TwoCommits {
    let repository = TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("second.txt", "world")
        .with_commit("Second commit")
        .build();
    let [first, second] = ["HEAD~1", "HEAD"].map(|name| repository.id_of(name));

    TwoCommits {
        repository,
        first,
        second,
    }
}

/// `feature` is one commit ahead of `main`, the branch HEAD is on, and adds `feature.txt`.
pub(crate) fn feature_ahead() -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .build()
}

/// `feature` adds `feature.txt` to the first commit, and `main`, the branch HEAD is on,
/// adds `main.txt`.
pub(crate) fn diverged() -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .build()
}

/// `feature` and `main`, the branch HEAD is on, each changed `file.txt` its own way.
pub(crate) fn diverged_on_one_file() -> TestRepository {
    TestRepository::builder()
        .with_two_branches_changing("file.txt")
        .build()
}

/// The same as [`diverged_on_one_file`], with HEAD on `feature`.
pub(crate) fn on_feature_diverged_on_one_file() -> TestRepository {
    TestRepository::builder()
        .with_two_branches_changing("file.txt")
        .checkout("feature")
        .build()
}

/// `feature` has two commits over `main`, the branch HEAD is on. The first one conflicts with
/// `main` over `file.txt`, and the second one writes `text` to `file`.
#[cfg(unix)]
pub(crate) fn feature_conflicting_then_writing(file: &str, text: &str) -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("First on feature")
        .with_file(file, text)
        .with_commit("Second on feature")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .build()
}

/// HEAD on a branch with no commit, as `git switch --orphan` makes one, and the commit left
/// behind, which changed `file.txt`.
#[cfg(unix)]
pub(crate) fn on_a_branch_with_no_commit() -> (TestRepository, CommitId) {
    let repository = TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("file.txt", "changed")
        .with_commit("Change")
        .build();
    let change = repository.id_of("HEAD");
    git(repository.repo_path(), &["switch", "--orphan", "empty"]);

    (repository, change)
}

/// Two commits over `staged.txt` and `unstaged.txt`, each with an edit, one staged and one
/// not, and the first commit's id. Only the second commit has `later.txt`.
pub(crate) fn with_a_staged_and_an_unstaged_edit() -> (TestRepository, CommitId) {
    let repository = TestRepository::builder()
        .with_file("staged.txt", "base")
        .with_file("unstaged.txt", "base")
        .with_commit("Initial commit")
        .with_file("later.txt", "later")
        .with_commit("Second commit")
        .build();
    stage(&repository.repo(), &[("staged.txt", "staged edit")]);
    repository.write("unstaged.txt", "unstaged edit");
    let first = repository.id_of("HEAD~1");

    (repository, first)
}

/// `feature` is two commits ahead of `main`, the branch HEAD is on, and each adds a file.
pub(crate) fn feature_two_ahead() -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("a.txt", "a")
        .with_commit("First feature commit")
        .with_file("b.txt", "b")
        .with_commit("Second feature commit")
        .checkout("main")
        .build()
}

/// `feature` changed `a` and `b` of the three files that `main`, the branch HEAD is on,
/// holds as `base`.
pub(crate) fn feature_changing_a_and_b() -> TestRepository {
    TestRepository::builder()
        .with_file("a", "base")
        .with_file("b", "base")
        .with_file("c", "base")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("a", "feature")
        .with_file("b", "feature")
        .with_commit("Feature edit")
        .checkout("main")
        .build()
}

/// `main`, the branch HEAD is on, records a submodule at `name` that `before` lacks.
pub(crate) fn with_a_submodule(name: &str) -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("file.txt", "base")
        .with_commit("base")
        .with_branch("before")
        .build();
    repository.commit_submodule(name);

    repository
}

/// As [`with_a_submodule`], with a second commit in the submodule that `main` does not
/// record.
pub(crate) fn with_a_moved_submodule(name: &str) -> TestRepository {
    let repository = with_a_submodule(name);
    repository.move_submodule(name);

    repository
}

/// The commit of `feature` is also `topic` on the remote `remote`.
pub(crate) fn with_topic_on(remote: &str) -> TestRepository {
    with_feature_fetched_as(
        &format!("refs/remotes/{remote}/topic"),
        remote,
        &format!("+refs/heads/*:refs/remotes/{remote}/*"),
    )
}

/// The commit of `feature` is also `tracking`, which the remote `remote` writes by `refspec`.
pub(crate) fn with_feature_fetched_as(
    tracking: &str,
    remote: &str,
    refspec: &str,
) -> TestRepository {
    let repository = feature_changing_a_and_b();
    let feature = repository.id_of("feature");
    let repo = repository.repo();
    repo.remote_with_fetch(remote, "file:///nowhere", refspec)
        .unwrap();
    repo.reference(tracking, feature.oid(), false, "fetch")
        .unwrap();

    repository
}
