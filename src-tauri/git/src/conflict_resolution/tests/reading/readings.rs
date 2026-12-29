use crate::conflict_resolution::{ConflictSides, MergeReadPurpose};
use crate::conflicted_file::MergeRegion;
use crate::error::Code;
use crate::test_lines::lines;
use crate::test_repo::TestRepository;

pub(super) fn merged_into(text: &str) -> [MergeRegion; 1] {
    [MergeRegion::Merged {
        ours_lines: lines("main content"),
        theirs_lines: lines("feature content"),
        merged_lines: lines(text),
    }]
}

pub(super) fn read_to_take_a_side(repository: &TestRepository) -> Result<ConflictSides, Code> {
    ConflictSides::read(
        &repository.repo(),
        &"file.txt".into(),
        MergeReadPurpose::Resolution,
    )
    .map_err(|error| error.code)
}
