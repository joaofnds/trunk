use super::fixture::{conflicted_between, read, record_the_base_as};
use crate::conflict_resolution::{ConflictSides, MergeReadPurpose};
use crate::conflicted_file::MergeRegion;
use crate::error::Code;
use crate::test_lines::lines;
use crate::test_repo::TestRepository;
use crate::test_repo::stops::merge_stopped_on_a_conflict;

#[test]
fn has_the_sides_of_the_conflict_git_wrote() {
    let repository = merge_stopped_on_a_conflict();

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [MergeRegion::Conflict {
            ours_lines: lines("main content"),
            theirs_lines: lines("feature content"),
        }]
    );
}

#[test]
fn has_no_base_where_both_sides_added_the_file() {
    let repository = TestRepository::builder()
        .with_file("other.txt", "other")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("added.txt", "feature version")
        .with_commit("Add it on feature")
        .checkout("main")
        .with_file("added.txt", "main version")
        .with_commit("Add it on main")
        .with_conflict("feature")
        .build();

    let sides = read(&repository, "added.txt").unwrap();

    assert_eq!(sides.base_oid, None);
    assert_eq!(
        sides.regions[0],
        MergeRegion::Conflict {
            ours_lines: lines("main version"),
            theirs_lines: lines("feature version"),
        }
    );
}

#[test]
fn finds_markers_of_the_size_the_attributes_set() {
    let repository =
        conflicted_between(["hello\n", "main content\n=======\n", "feature content\n"]);
    repository.write(".gitattributes", "file.txt conflict-marker-size=9\n");
    repository.write(
        "file.txt",
        "<<<<<<<<< HEAD\nmain content\n=======\n=========\nfeature content\n>>>>>>>>> feature\n",
    );

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(
        sides.regions[0],
        MergeRegion::Conflict {
            ours_lines: lines("main content\n======="),
            theirs_lines: lines("feature content"),
        }
    );
}

/// Git writes markers of its default size where the attribute holds no usable one.
#[test]
fn finds_markers_of_the_default_size_where_the_attributes_set_zero() {
    let repository = merge_stopped_on_a_conflict();
    repository.write(".gitattributes", "file.txt conflict-marker-size=0\n");

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(
        sides.regions[0],
        MergeRegion::Conflict {
            ours_lines: lines("main content"),
            theirs_lines: lines("feature content"),
        }
    );
}

#[test]
fn has_no_base_where_it_was_a_link() {
    let repository = merge_stopped_on_a_conflict();
    record_the_base_as(&repository, 0o120_000);

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(sides.base_oid, None);
}

/// Git leaves the current side of a file it is told not to merge in the working tree, with
/// no markers. Read as a clean merge, taking the incoming side would save the current one.
#[test]
fn finds_the_conflict_in_a_file_git_did_not_merge() {
    let current = "a\nmain content\nz\n";
    let repository = conflicted_between(["a\nhello\nz\n", current, "a\nfeature content\nz\n"]);
    repository.write(".gitattributes", "file.txt -merge\n");
    repository.write("file.txt", current);

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [
            MergeRegion::Merged {
                ours_lines: lines("a"),
                theirs_lines: lines("a"),
                merged_lines: lines("a"),
            },
            MergeRegion::Conflict {
                ours_lines: lines("main content"),
                theirs_lines: lines("feature content"),
            },
            MergeRegion::Merged {
                ours_lines: lines("z\n"),
                theirs_lines: lines("z\n"),
                merged_lines: lines("z\n"),
            },
        ]
    );
}

#[test]
fn finds_the_conflict_in_a_file_the_binary_driver_did_not_merge() {
    let repository = merge_stopped_on_a_conflict();
    repository.write(".gitattributes", "file.txt merge=binary\n");
    repository.write("file.txt", "main content");

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [MergeRegion::Conflict {
            ours_lines: lines("main content"),
            theirs_lines: lines("feature content"),
        }]
    );
}

mod once_the_user_resolved_the_file {
    use super::*;

    fn merged_into(text: &str) -> [MergeRegion; 1] {
        [MergeRegion::Merged {
            ours_lines: lines("main content"),
            theirs_lines: lines("feature content"),
            merged_lines: lines(text),
        }]
    }

    #[test]
    fn has_what_they_wrote_as_merged() {
        let repository = merge_stopped_on_a_conflict();
        repository.write("file.txt", "both\n");

        let sides = read(&repository, "file.txt").unwrap();

        assert_eq!(sides.regions, merged_into("both\n"));
    }

    #[test]
    fn has_what_they_wrote_as_merged_where_git_did_not_merge_it() {
        let repository = merge_stopped_on_a_conflict();
        repository.write(".gitattributes", "file.txt -merge\n");
        repository.write("file.txt", "both\n");

        let sides = read(&repository, "file.txt").unwrap();

        assert_eq!(sides.regions, merged_into("both\n"));
    }

    #[test]
    fn has_the_current_side_as_merged_where_they_kept_it() {
        let repository = merge_stopped_on_a_conflict();
        repository.write("file.txt", "main content");

        let sides = read(&repository, "file.txt").unwrap();

        assert_eq!(sides.regions, merged_into("main content"));
    }
}

mod to_take_a_side {
    use super::*;

    fn read_to_take_a_side(repository: &TestRepository) -> Result<ConflictSides, Code> {
        ConflictSides::read(&repository.repo(), "file.txt", MergeReadPurpose::Resolution)
            .map_err(|error| error.code)
    }

    #[test]
    fn has_what_the_editor_has() {
        let repository = merge_stopped_on_a_conflict();

        let sides = read_to_take_a_side(&repository);

        assert_eq!(sides, Ok(read(&repository, "file.txt").unwrap()));
    }

    #[test]
    fn is_refused_once_the_file_holds_no_conflict() {
        let repository = merge_stopped_on_a_conflict();
        repository.write("file.txt", "main content");

        let sides = read_to_take_a_side(&repository);

        assert_eq!(sides, Err(Code::NoConflictRegions));
    }
}
