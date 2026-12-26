use super::stopped_rebases::onto_main;
use crate::test_repo::TestRepository;

/// Git took the uncommitted change away, and was killed before it wrote the rebase down.
pub(super) fn killed_before_it_began() -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("notes.txt", "notes")
        .with_commit("Initial commit")
        .with_branch("feature")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .build();
    repository.set_config(&[("rebase.autoStash", "true")]);
    repository.install_hook("pre-rebase", "kill -KILL $PPID");
    repository.write("notes.txt", "uncommitted notes");
    onto_main(&repository).unwrap_err();

    repository
}
