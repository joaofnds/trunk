use crate::conflict_resolution::{
    self, ConflictSides, Draft, MergeBaseSelection, MergeBaseView, MergeReadPurpose, ShownBase,
};
use crate::error::TrunkError;
use crate::git_process::on_path;
use crate::test_repo::TestRepository;

pub(in super::super) fn read(
    repository: &TestRepository,
    path: &str,
) -> Result<ConflictSides, TrunkError> {
    ConflictSides::read(&repository.repo(), path, MergeReadPurpose::Editor)
}

/// The base of the first conflict in `file.txt`, whose sides hold `ours` and `theirs`.
pub(in super::super) fn base_of(
    repository: &TestRepository,
    ours: &str,
    theirs: &str,
) -> Result<MergeBaseView, TrunkError> {
    let shown = ShownBase {
        file: "file.txt",
        blob: read(repository, "file.txt")?.base_oid.unwrap(),
    };
    let selection = MergeBaseSelection {
        ordinal: 0,
        ours: lines(ours),
        theirs: lines(theirs),
    };

    MergeBaseView::read(&repository.repo(), shown, &selection)
}

/// Saves `text` as the resolution of the conflict as it is now.
pub(in super::super) fn save(
    repository: &TestRepository,
    path: &str,
    text: &str,
) -> Result<(), TrunkError> {
    let revision = read(repository, path)?.revision;

    save_over(repository, path, text, &revision)
}

/// Saves `text` as the resolution of the conflict as it was at `revision`.
pub(in super::super) fn save_over(
    repository: &TestRepository,
    path: &str,
    text: &str,
    revision: &str,
) -> Result<(), TrunkError> {
    let draft = Draft { text, revision };

    conflict_resolution::save(&repository.repo(), path, draft, on_path)
}

pub(in super::super) fn is_conflicted(repository: &TestRepository) -> bool {
    repository.repo().index().unwrap().has_conflicts()
}

pub(in super::super) fn lines(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}
