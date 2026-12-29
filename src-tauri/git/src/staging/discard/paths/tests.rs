mod discarding_the_whole_list;
mod fixtures;
#[cfg(target_os = "macos")]
mod while_another_program_has_the_file_open;

use std::fs;
use std::path::Path;

use git2::Repository;

use super::discard_paths;
use crate::error::Code;
#[cfg(not(target_os = "macos"))]
use crate::staging::test_staging::stage_paths;
#[cfg(not(target_os = "macos"))]
use crate::status::{Change, working_tree};
#[cfg(not(target_os = "macos"))]
use crate::test_repo::file;
use crate::test_repo::histories::{with_a_file_marked_intent_to_add, with_a_moved_submodule};
use crate::test_repo::lookalikes::{self, NOT_UTF8, READS_THE_SAME};
use crate::test_repo::{
    TestRepository, code, commit_files, conflict, fixture, replace_with_a_directory,
    replace_with_a_link, stage,
};
use fixtures::{committed, edited};

#[test]
fn discarding_an_edited_file_puts_the_committed_one_back() {
    let repository = edited("a", "committed", "edited");

    discard_paths(&repository.repo(), &["a".into()]).unwrap();

    repository.assert_file_content("a", "committed");
}

#[test]
fn discarding_an_edit_on_top_of_a_staged_one_puts_the_staged_one_back() {
    let repository = committed("a", "committed");
    stage(&repository.repo(), &[("a", "staged")]);
    repository.write("a", "staged and edited");

    discard_paths(&repository.repo(), &["a".into()]).unwrap();

    repository.assert_file_content("a", "staged");
    assert_eq!(repository.staged_content("a"), "staged");
}

#[test]
fn discarding_a_deletion_brings_the_file_back() {
    let repository = committed("a", "committed");
    fs::remove_file(repository.repo_path().join("a")).unwrap();

    discard_paths(&repository.repo(), &["a".into()]).unwrap();

    repository.assert_file_content("a", "committed");
}

#[test]
fn discarding_a_deletion_brings_the_file_back_into_a_folder_that_still_stands() {
    let repository = TestRepository::builder()
        .with_file("folder/a", "committed")
        .with_file("folder/b", "beside it")
        .with_commit("base")
        .build();
    fs::remove_file(repository.repo_path().join("folder/a")).unwrap();

    discard_paths(&repository.repo(), &["folder/a".into()]).unwrap();

    repository.assert_file_content("folder/a", "committed");
}

#[test]
fn discarding_an_untracked_file_deletes_it() {
    let repository = committed("kept", "base");
    repository.write("new", "new");

    discard_paths(&repository.repo(), &["new".into()]).unwrap();

    assert!(!repository.repo_path().join("new").exists());
}

#[test]
fn discarding_the_only_file_of_a_folder_keeps_the_folder() {
    let repository = committed("kept", "base");
    let folder = repository.repo_path().join("nested/folder");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("new"), "new").unwrap();

    discard_paths(&repository.repo(), &["nested/folder/new".into()]).unwrap();

    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
}

#[test]
fn discarding_a_file_marked_intent_to_add_deletes_it_and_takes_the_mark_off() {
    let repository = with_a_file_marked_intent_to_add("new");

    discard_paths(&repository.repo(), &["new".into()]).unwrap();

    assert!(!repository.repo_path().join("new").exists());
    repository.assert_status_clean();
}

#[test]
fn discarding_several_files_leaves_a_change_to_any_other() {
    let repository = TestRepository::builder()
        .with_file("edited", "committed")
        .with_file("deleted", "committed")
        .with_file("other", "committed")
        .with_commit("base")
        .build();
    repository.write("edited", "edited");
    repository.write("other", "edited");
    repository.write("new", "new");
    fs::remove_file(repository.repo_path().join("deleted")).unwrap();

    discard_paths(
        &repository.repo(),
        &["edited".into(), "deleted".into(), "new".into()],
    )
    .unwrap();

    assert_eq!(repository.changed_paths().unstaged, ["other"]);
}

#[test]
fn discarding_an_untracked_file_alone_puts_no_tracked_file_back() {
    let repository = edited("a", "committed", "edited");
    repository.write("new", "new");

    discard_paths(&repository.repo(), &["new".into()]).unwrap();

    repository.assert_file_content("a", "edited");
}

#[test]
fn discarding_no_files_leaves_every_change() {
    let repository = edited("a", "committed", "edited");

    discard_paths(&repository.repo(), &[]).unwrap();

    repository.assert_file_content("a", "edited");
}

#[test]
fn discarding_refuses_a_file_with_no_change_and_leaves_the_others() {
    let repository = TestRepository::builder()
        .with_file("edited", "committed")
        .with_file("unchanged", "committed")
        .with_commit("base")
        .build();
    repository.write("edited", "edited");
    repository.write("new", "new");

    let discarded = code(discard_paths(
        &repository.repo(),
        &["edited".into(), "new".into(), "unchanged".into()],
    ));

    assert_eq!(
        (discarded, repository.changed_paths().unstaged),
        (
            Err(Code::FileNotFound),
            vec!["edited".to_owned(), "new".to_owned()]
        )
    );
}

#[test]
fn discarding_in_a_repository_with_no_working_tree_refuses_for_that_reason() {
    let dir = tempfile::tempdir().unwrap();
    let repo = Repository::init_bare(dir.path()).unwrap();

    let discarded = code(discard_paths(&repo, &["a".into()]));

    assert_eq!(discarded, Err(Code::BareRepo));
}

#[test]
fn discarding_refuses_a_file_with_a_conflict_and_leaves_the_others() {
    let (dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);
    fs::write(dir.path().join("new"), "new").unwrap();

    let discarded = code(discard_paths(&repo, &["new".into(), "a".into()]));

    assert_eq!(discarded, Err(Code::FileConflicted));
    assert!(dir.path().join("new").exists());
}

#[test]
fn discarding_refuses_a_submodule_and_leaves_the_others() {
    let repository = with_a_moved_submodule("module");
    repository.write("file.txt", "edited");

    let discarded = code(discard_paths(
        &repository.repo(),
        &["file.txt".into(), "module".into()],
    ));

    assert_eq!(discarded, Err(Code::Unsupported));
    repository.assert_file_content("file.txt", "edited");
}

#[test]
fn discarding_the_deletion_of_a_submodule_brings_its_empty_folder_back() {
    let repository = with_a_moved_submodule("module");
    fs::remove_dir_all(repository.repo_path().join("module")).unwrap();

    discard_paths(&repository.repo(), &["module".into()]).unwrap();

    repository.assert_status_clean();
}

#[test]
fn discarding_a_file_git_writes_with_other_line_endings_leaves_it_unchanged() {
    let repository = committed("a", "one\ntwo\n");
    repository.set_config(&[("core.autocrlf", "true")]);
    repository.write("a", "one\nedited\n");

    discard_paths(&repository.repo(), &["a".into()]).unwrap();

    repository.assert_file_content("a", "one\r\ntwo\r\n");
    repository.assert_status_clean();
}

#[test]
fn discarding_waits_for_another_writer_and_finds_no_change_in_a_file_it_staged() {
    let repository = committed("a", "committed");

    let discarded =
        code(repository.act_while_another_writer_stages("a", || {
            discard_paths(&repository.repo(), &["a".into()])
        }));

    assert_eq!(discarded, Err(Code::FileNotFound));
    repository.assert_file_content("a", "a");
}

mod when_the_name_could_mean_another_file {
    use super::*;

    #[test]
    fn leaves_the_names_a_pattern_matches() {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[("a[1]", Some("committed")), ("a1", Some("committed"))],
        );
        fs::write(dir.path().join("a[1]"), "edited").unwrap();
        fs::write(dir.path().join("a1"), "edited").unwrap();

        discard_paths(&repo, &["a[1]".into()]).unwrap();

        assert_eq!(
            ["a[1]", "a1"].map(|name| fs::read_to_string(dir.path().join(name)).unwrap()),
            ["committed", "edited"]
        );
    }

    #[test]
    fn puts_back_a_file_with_a_backslash_in_its_name() {
        let repository = edited(r"back\slash", "committed", "edited");

        discard_paths(&repository.repo(), &[r"back\slash".into()]).unwrap();

        repository.assert_file_content(r"back\slash", "committed");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reports_a_name_the_disk_refuses_and_leaves_the_file_whose_name_reads_the_same() {
        let repository = lookalikes::both_staged();

        let discarded = code(discard_paths(&repository.repo(), &[NOT_UTF8.into()]));

        assert_eq!(discarded, Err(Code::IoError));
        repository.assert_file_content(READS_THE_SAME, "keep staged");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn puts_back_a_name_that_is_not_utf8_and_leaves_the_file_whose_name_reads_the_same() {
        let repository = lookalikes::both_untracked();
        stage_paths(&repository.repo(), &[NOT_UTF8.into()]).unwrap();
        lookalikes::write_the_name_that_is_not_utf8(&repository, "edited");

        discard_paths(&repository.repo(), &[NOT_UTF8.into()]).unwrap();

        assert_eq!(
            working_tree(&repository.repo()).unwrap().unstaged,
            [file(READS_THE_SAME, Change::New)]
        );
    }
}

mod when_something_else_took_the_files_place {
    use super::*;

    #[test]
    fn keeps_a_folder_and_what_it_holds() {
        let repository = committed("item", "committed");
        replace_with_a_directory(&repository.repo(), "item");

        let discarded = code(discard_paths(&repository.repo(), &["item".into()]));

        assert_eq!(discarded, Err(Code::IoError));
        repository.assert_file_content("item/nested", "new\n");
    }

    #[test]
    fn keeps_a_link_and_the_file_it_points_at() {
        let repository = committed("item", "committed");
        repository.write("target", "keep");
        replace_with_a_link(&repository.repo(), "item", "target");

        let discarded = code(discard_paths(&repository.repo(), &["item".into()]));

        let link = fs::read_link(repository.repo_path().join("item")).unwrap();
        assert_eq!(
            (discarded, link.as_path()),
            (Err(Code::IoError), Path::new("target"))
        );
        repository.assert_file_content("target", "keep");
    }

    #[test]
    fn keeps_an_edit_that_another_name_shares() {
        let repository = edited("item", "committed", "edited");
        fs::hard_link(
            repository.repo_path().join("item"),
            repository.repo_path().join("alias"),
        )
        .unwrap();

        let discarded = code(discard_paths(&repository.repo(), &["item".into()]));

        assert_eq!(discarded, Err(Code::IoError));
        repository.assert_file_content("item", "edited");
        repository.assert_file_content("alias", "edited");
    }
}
