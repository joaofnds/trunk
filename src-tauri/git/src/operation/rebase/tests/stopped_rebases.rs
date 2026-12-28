use crate::error::TrunkError;
use crate::git_process::on_path;
use crate::operation::conflict_stop::{ConflictStop, StoppedOperation};
use crate::operation::integration::Integration;
use crate::operation::rebase::{abort, start};
use crate::ref_name::RefName;
use crate::test_repo::histories::{
    feature_conflicting_then_writing, on_feature_diverged_on_one_file,
};
use crate::test_repo::{TestRepository, git, git_that_stops};

pub(super) fn onto_main(repository: &TestRepository) -> Result<Integration, TrunkError> {
    start(&repository.repo(), &RefName("main".to_owned()), on_path)
}

pub(super) fn stopped_on_a_conflict() -> TestRepository {
    let repository = on_feature_diverged_on_one_file();
    onto_main(&repository).unwrap();

    repository
}

/// `feature` has two commits over `main`, and git stopped on the first one, which conflicts.
/// The second one writes `text` to `file`.
pub(super) fn stopped_before_one_that_writes(file: &str, text: &str) -> TestRepository {
    let repository = feature_conflicting_then_writing(file, text);
    git(repository.repo_path(), &["switch", "feature"]);
    onto_main(&repository).unwrap();

    repository
}

pub(super) fn stopped_in_a_list_edited_with(editor: &str) -> TestRepository {
    let repository = stopped_before_one_that_writes("other.txt", "other");
    abort(&repository.repo(), on_path).unwrap();
    repository.set_config(&[("core.editor", "false"), ("sequence.editor", editor)]);
    git_that_stops(repository.repo_path(), &["rebase", "--interactive", "main"]);

    repository
}

pub(super) fn stopped_at(repository: &TestRepository) -> String {
    repository.commit_at("REBASE_HEAD").summary
}

pub(super) fn stop_on_the_tip_of_feature(repository: &TestRepository) -> ConflictStop {
    ConflictStop {
        operation: StoppedOperation::Rebase,
        commit: repository.id_of("feature"),
    }
}
