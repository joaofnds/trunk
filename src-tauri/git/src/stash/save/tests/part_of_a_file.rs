use std::fs;
#[cfg(unix)]
use std::path::Path;

use crate::error::Code;
use crate::stash::save_staged;
use crate::stash::tests::fixture::{newest, stashes};
use crate::test_repo::{ChangedPaths, TestRepository, by, commit_index, stage, stage_removal};

const COMMITTED: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n";

fn committed(content: &str) -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", content)
        .with_commit("Initial commit")
        .build()
}

#[cfg(unix)]
fn executable_bits(file: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt as _;

    file.metadata().unwrap().permissions().mode() & 0o111
}

fn assert_refused_naming(repository: &TestRepository, file: &str) {
    let refused = save_staged(&repository.repo(), "wip").unwrap_err();

    assert_eq!(refused.code, Code::CannotSeparateChanges);
    assert_eq!(
        refused.message,
        format!(
            "Cannot separate staged and unstaged changes in {file}. Commit or discard the unstaged changes to these files, then stash."
        )
    );
    assert_eq!(stashes(repository), []);
}

#[test]
fn leaves_the_unstaged_edit_of_another_file() {
    let repository = TestRepository::builder()
        .with_file("staged.txt", "committed")
        .with_file("unstaged.txt", "committed")
        .with_commit("Initial commit")
        .build();
    stage(&repository.repo(), &[("staged.txt", "staged edit")]);
    repository.write("unstaged.txt", "unstaged edit");

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("staged.txt", "committed");
    repository.assert_file_content("unstaged.txt", "unstaged edit");
    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            unstaged: vec!["unstaged.txt".to_owned()],
            ..ChangedPaths::default()
        }
    );
    let stash = newest(&repository);
    repository.assert_stash_content(stash, "staged.txt", "staged edit");
    repository.assert_stash_content(stash, "unstaged.txt", "committed");
}

#[test]
fn keeps_an_unstaged_edit_to_another_part_of_a_staged_file() {
    let repository = committed(COMMITTED);
    let staged = COMMITTED.replacen("1\n", "1 staged\n", 1);
    stage(&repository.repo(), &[("file.txt", &staged)]);
    repository.write("file.txt", staged.replace("10\n", "10 unstaged\n"));

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("file.txt", &COMMITTED.replace("10\n", "10 unstaged\n"));
    repository.assert_stash_content(newest(&repository), "file.txt", &staged);
}

#[cfg(unix)]
#[test]
fn keeps_an_unstaged_executable_bit() {
    let repository = committed("committed\n");
    stage(&repository.repo(), &[("file.txt", "staged\n")]);
    let script = repository.repo_path().join("file.txt");
    crate::test_repo::make_executable(&script);

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("file.txt", "committed\n");
    assert_ne!(executable_bits(&script), 0);
}

#[test]
fn refuses_a_file_whose_staged_and_unstaged_edits_overlap() {
    let repository = committed("original\n");
    stage(&repository.repo(), &[("file.txt", "staged edit\n")]);
    repository.write("file.txt", "unstaged edit\n");
    let before = repository.changed_paths();

    assert_refused_naming(&repository, "file.txt");

    repository.assert_file_content("file.txt", "unstaged edit\n");
    assert_eq!(repository.changed_paths(), before);
}

#[test]
fn refuses_a_new_file_edited_since_it_was_staged() {
    let repository = committed("original\n");
    stage(&repository.repo(), &[("new.txt", "staged\n")]);
    repository.write("new.txt", "edited since\n");

    assert_refused_naming(&repository, "new.txt");

    repository.assert_file_content("new.txt", "edited since\n");
}

#[test]
fn refuses_a_staged_deletion_of_a_file_that_is_there_again() {
    let repository = committed("original\n");
    stage_removal(&repository.repo(), "file.txt");
    repository.write("file.txt", "there again\n");

    assert_refused_naming(&repository, "file.txt");

    repository.assert_file_content("file.txt", "there again\n");
}

#[test]
fn names_a_file_whose_name_is_not_utf_8_by_its_bytes() {
    let repository = committed("original\n");
    repository.stage_only_in_the_index(b"name-\xff", b"raw");

    assert_refused_naming(&repository, r"name-\xff");
}

#[test]
fn refuses_a_staged_file_deleted_since() {
    let repository = committed("original\n");
    stage(&repository.repo(), &[("file.txt", "staged\n")]);
    fs::remove_file(repository.repo_path().join("file.txt")).unwrap();

    assert_refused_naming(&repository, "file.txt");
}

#[test]
fn refuses_a_binary_file_edited_since_it_was_staged() {
    let committed_bytes = format!("\0{COMMITTED}");
    let repository = committed(&committed_bytes);
    let staged = committed_bytes.replacen("1\n", "1 staged\n", 1);
    stage(&repository.repo(), &[("file.txt", &staged)]);
    repository.write("file.txt", staged.replace("10\n", "10 unstaged\n"));

    assert_refused_naming(&repository, "file.txt");
}

#[test]
fn refuses_a_file_edited_since_it_was_staged_when_a_users_filter_converts_it() {
    let repository = committed(COMMITTED);
    let repo = repository.repo();
    stage(&repo, &[(".gitattributes", "file.txt filter=upper\n")]);
    commit_index(&repo, &by("Mia", 100), "convert it");
    let staged = COMMITTED.replacen("1\n", "1 staged\n", 1);
    stage(&repo, &[("file.txt", &staged)]);
    repository.write("file.txt", staged.replace("10\n", "10 unstaged\n"));

    assert_refused_naming(&repository, "file.txt");
}

#[cfg(unix)]
#[test]
fn takes_a_staged_executable_bit_out_from_under_an_unstaged_edit() {
    let repository = committed("committed\n");
    let script = repository.repo_path().join("file.txt");
    crate::test_repo::make_executable(&script);
    stage(&repository.repo(), &[("file.txt", "committed\n")]);
    repository.write("file.txt", "unstaged edit\n");

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("file.txt", "unstaged edit\n");
    assert_eq!(executable_bits(&script), 0);
}
