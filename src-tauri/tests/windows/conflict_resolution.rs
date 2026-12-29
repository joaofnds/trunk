use std::path::Path;

use trunk_git::conflict_resolution::{ConflictSides, Draft, MergeReadPurpose, save};
use trunk_git::test_repo::{conflict, fixture};
use trunk_lib::user_git;

#[test]
fn a_saved_resolution_is_written_and_staged() {
    let (dir, repo) = fixture();
    conflict(&repo, "file.txt", ["base", "ours", "theirs"]);
    let sides = ConflictSides::read(&repo, &"file.txt".into(), MergeReadPurpose::Editor).unwrap();

    save(
        &repo,
        &"file.txt".into(),
        Draft {
            text: "resolved",
            revision: &sides.revision,
        },
        user_git::command,
    )
    .unwrap();

    let written = std::fs::read(dir.path().join("file.txt")).unwrap();
    assert_eq!(written, b"resolved");
    let index = repo.index().unwrap();
    assert!(!index.has_conflicts());
    let staged = index.get_path(Path::new("file.txt"), 0).unwrap();
    assert_eq!(repo.find_blob(staged.id).unwrap().content(), b"resolved");
}
