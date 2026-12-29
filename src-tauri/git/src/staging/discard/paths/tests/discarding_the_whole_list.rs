mod swapped_places;

use std::fs;
use std::path::PathBuf;

use git2::Repository;

use super::super::{DiscardBatch, delete_untracked, discard_all};
use super::fixtures::{committed, discard_the_whole_list, edited, listed};
use crate::error::Code;
use crate::test_repo::histories::{with_a_file_marked_intent_to_add, with_a_moved_submodule};
#[cfg(not(target_os = "macos"))]
use crate::test_repo::lookalikes::{self, NOT_UTF8, READS_THE_SAME};
use crate::test_repo::{
    HeldMode, TestRepository, code, conflict, fixture, replace_with_a_directory, stage,
};

#[test]
fn puts_edited_files_back_and_deletes_untracked_ones() {
    let repository = edited("a", "committed", "edited");
    repository.write("new", "new");

    discard_the_whole_list(&repository).unwrap();

    repository.assert_file_content("a", "committed");
    repository.assert_status_clean();
}

#[test]
fn puts_the_staged_version_back_and_keeps_it_staged() {
    let repository = committed("a", "committed");
    stage(&repository.repo(), &[("a", "staged")]);
    repository.write("a", "staged and edited");

    discard_the_whole_list(&repository).unwrap();

    repository.assert_file_content("a", "staged");
    assert_eq!(repository.staged_content("a"), "staged");
}

#[test]
fn deletes_the_folders_an_untracked_file_leaves_empty() {
    let repository = committed("kept", "base");
    let nested = repository.repo_path().join("nested");
    fs::create_dir_all(nested.join("folder")).unwrap();
    fs::write(nested.join("folder/new"), "new").unwrap();

    discard_the_whole_list(&repository).unwrap();

    assert!(!nested.exists());
}

#[test]
fn deletes_a_file_marked_intent_to_add_and_takes_the_mark_off() {
    let repository = with_a_file_marked_intent_to_add("new");

    discard_the_whole_list(&repository).unwrap();

    assert!(!repository.repo_path().join("new").exists());
    repository.assert_status_clean();
}

#[cfg(not(target_os = "macos"))]
#[test]
fn deletes_a_name_that_is_not_utf8_and_leaves_the_file_whose_name_reads_the_same() {
    let repository = lookalikes::both_untracked();

    discard_all(&repository.repo(), &[NOT_UTF8.into()]).unwrap();

    assert_eq!(repository.changed_paths().unstaged, [READS_THE_SAME]);
}

#[test]
fn leaves_the_changes_made_after_the_user_confirmed() {
    let repository = TestRepository::builder()
        .with_file("a", "committed")
        .with_file("b", "committed")
        .with_commit("base")
        .build();
    repository.write("a", "edited");
    repository.write("new", "new");
    let confirmed = listed(&repository);
    repository.write("b", "edited later");
    repository.write("newer", "new");

    discard_all(&repository.repo(), &confirmed).unwrap();

    assert_eq!(repository.changed_paths().unstaged, ["b", "newer"]);
}

#[test]
fn counts_a_change_that_is_already_gone_as_discarded() {
    let repository = committed("a", "committed");

    let discarded = code(discard_all(
        &repository.repo(),
        &["a".into(), "gone".into()],
    ));

    assert_eq!(discarded, Ok(()));
}

#[test]
fn counts_a_new_file_deleted_since_the_list_was_read_as_discarded() {
    let repository = committed("kept", "base");
    repository.write("new", "new");
    let new = [PathBuf::from("new")];
    let repo = repository.repo();
    let mut batch = DiscardBatch::inspect(&repo, [new[0].as_path()]).unwrap();
    fs::remove_file(repository.repo_path().join("new")).unwrap();

    let deleted = code(delete_untracked(&mut batch, &new));

    assert_eq!(deleted, Ok(()));
}

#[test]
fn leaves_a_repository_nested_in_this_one() {
    let repository = committed("kept", "base");
    let nested = repository.repo_path().join("nested");
    Repository::init(&nested).unwrap();
    fs::write(nested.join("work"), "its own work").unwrap();
    repository.write("new", "new");

    discard_the_whole_list(&repository).unwrap();

    repository.assert_file_content("nested/work", "its own work");
    assert_eq!(repository.changed_paths().unstaged, ["nested/"]);
}

#[test]
fn leaves_the_resolution_of_a_conflict_in_progress() {
    let (dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);
    let repository = TestRepository::from(dir);
    repository.write("a", "half resolved");
    repository.write("new", "new");

    discard_the_whole_list(&repository).unwrap();

    repository.assert_file_content("a", "half resolved");
    assert!(repository.repo().index().unwrap().has_conflicts());
}

#[test]
fn refuses_a_file_that_got_a_conflict_and_leaves_the_others() {
    let (dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);
    fs::write(dir.path().join("new"), "new").unwrap();

    let discarded = code(discard_all(&repo, &["new".into(), "a".into()]));

    assert_eq!(discarded, Err(Code::FileConflicted));
    assert!(dir.path().join("new").exists());
}

#[test]
fn reports_a_submodule_it_left_once_every_other_change_is_gone() {
    let repository = with_a_moved_submodule("module");
    repository.write("file.txt", "edited");
    repository.write("new", "new");

    let refused = discard_the_whole_list(&repository).unwrap_err();

    assert_eq!(refused.code, Code::Unsupported);
    assert!(refused.message.contains("module"), "{}", refused.message);
    assert_eq!(repository.changed_paths().unstaged, ["module"]);
}

#[test]
fn reports_the_untracked_files_that_will_not_delete_once_every_other_change_is_gone() {
    let repository = edited("a", "committed", "edited");
    let locked = repository.repo_path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::write(locked.join("a"), "kept").unwrap();
    fs::write(locked.join("b"), "kept").unwrap();
    repository.write("sorts after locked", "new");
    let held = HeldMode::new(&locked, 0o555, 0o755);

    let refused = discard_the_whole_list(&repository).unwrap_err();

    drop(held);
    assert_eq!(refused.code, Code::IoError);
    assert!(
        refused
            .message
            .starts_with("Could not delete locked/a and 1 more:"),
        "{}",
        refused.message
    );
    assert_eq!(
        repository.changed_paths().unstaged,
        ["locked/a", "locked/b"]
    );
}

#[test]
fn refuses_a_repository_with_no_working_tree_for_that_reason() {
    let dir = tempfile::tempdir().unwrap();
    let repo = Repository::init_bare(dir.path()).unwrap();

    let discarded = code(discard_all(&repo, &["a".into()]));

    assert_eq!(discarded, Err(Code::BareRepo));
}

#[test]
fn writes_files_by_the_attributes_that_remain() {
    let repository = edited("a", "committed\n", "edited\n");
    repository.write(".gitattributes", "a eol=crlf\n");

    discard_the_whole_list(&repository).unwrap();

    repository.assert_file_content("a", "committed\n");
}

#[test]
fn waits_for_another_writer_and_keeps_the_file_it_staged() {
    let repository = committed("a", "committed");

    repository
        .act_while_another_writer_stages("a", || discard_all(&repository.repo(), &["a".into()]))
        .unwrap();

    repository.assert_file_content("a", "a");
    assert_eq!(repository.staged_content("a"), "a");
}

mod when_a_file_and_a_folder_swapped_places {
    use super::swapped_places::with_a_file_in_the_folders_place;
    use super::*;

    #[test]
    fn brings_back_the_folder_a_new_file_replaced() {
        let repository = with_a_file_in_the_folders_place();

        discard_the_whole_list(&repository).unwrap();

        repository.assert_status_clean();
    }

    #[test]
    fn brings_back_the_file_a_new_folder_replaced() {
        let repository = committed("item", "committed");
        replace_with_a_directory(&repository.repo(), "item");

        discard_the_whole_list(&repository).unwrap();

        repository.assert_status_clean();
    }

    #[test]
    fn keeps_the_new_file_the_user_did_not_confirm() {
        let repository = with_a_file_in_the_folders_place();

        let discarded = code(discard_all(&repository.repo(), &["item/child".into()]));

        assert_eq!(discarded, Err(Code::IoError));
        repository.assert_file_content("item", "new");
    }
}
