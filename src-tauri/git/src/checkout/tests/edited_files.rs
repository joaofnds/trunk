use crate::checkout::commit;
use crate::test_repo::TestRepository;
use crate::test_repo::checkouts::REFUSING_EDITS;

/// The second commit adds the files and each has an edit since, so checking the first one out
/// would delete every edit.
pub(super) fn refusal_over_edits_to(files: &[&str]) -> String {
    let mut history = TestRepository::builder();
    history
        .with_file("file.txt", "hello")
        .with_commit("Initial commit");
    for file in files {
        history.with_file(file, "added");
    }
    let repository = history.with_commit("Second commit").build();
    for file in files {
        repository.write(file, "edited");
    }

    commit(
        &repository.repo(),
        repository.id_of("HEAD~1"),
        REFUSING_EDITS,
    )
    .unwrap_err()
    .message
}
