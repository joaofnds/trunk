use crate::branch::create;
use crate::error::TrunkError;
use crate::git_process::on_path;
use crate::test_repo::{ChangedPaths, TestRepository};

/// Asks for a branch at `feature`, whose files differ from the ones checked out, over an
/// edit it does not touch.
pub(crate) fn refusal_of(name: &str, repository: &TestRepository) -> TrunkError {
    let feature = repository.id_of("feature");
    repository.write("c", "edit");

    create(&repository.repo(), name, Some(feature), on_path).unwrap_err()
}

#[track_caller]
pub(crate) fn assert_nothing_moved(repository: &TestRepository) {
    repository.assert_head_at("main");
    repository.assert_file_content("a", "base");
    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            staged: Vec::new(),
            unstaged: vec!["c".to_owned()],
        }
    );
}
