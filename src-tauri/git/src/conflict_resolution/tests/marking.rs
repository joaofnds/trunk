mod marks;

use std::fs;
use std::os::unix::fs::symlink;

use super::fixture::{
    confirm, conflicted_files, conflicted_under_a_name_that_is_not_utf8, is_conflicted, mark,
    record_every_side_as,
};
use crate::error::Code;
use crate::git_process::on_path;
use crate::operation::merge;
use crate::test_repo::lookalikes::NOT_UTF8;
use crate::test_repo::stops::merge_stopped_on_a_conflict;
use marks::mark_file_txt;

mod asking_first {
    use super::marks::asks_about;
    use super::*;

    #[test]
    fn names_a_file_that_still_holds_a_conflict() {
        assert_eq!(
            asks_about(&merge_stopped_on_a_conflict()),
            ["file.txt".into()]
        );
    }

    #[test]
    fn finds_markers_of_the_size_the_attributes_set() {
        let repository = merge_stopped_on_a_conflict();
        repository.write(".gitattributes", "file.txt conflict-marker-size=9\n");
        repository.write(
            "file.txt",
            "<<<<<<<<< HEAD\nmain content\n=========\nfeature content\n>>>>>>>>> feature\n",
        );

        assert_eq!(asks_about(&repository), ["file.txt".into()]);
    }

    #[test]
    fn leaves_out_a_file_whose_markers_are_gone() {
        let repository = merge_stopped_on_a_conflict();
        repository.write("file.txt", "main content\n");

        assert_eq!(asks_about(&repository), Vec::new());
    }

    #[test]
    fn leaves_out_a_file_with_no_marker_but_a_separator() {
        let repository = merge_stopped_on_a_conflict();
        repository.write("file.txt", "Title\n=======\n");

        assert_eq!(asks_about(&repository), Vec::new());
    }

    #[test]
    fn leaves_out_a_binary_file() {
        let repository = merge_stopped_on_a_conflict();
        repository.write(
            "file.txt",
            "<<<<<<< HEAD\nmain\0\n=======\nfeature\0\n>>>>>>> feature\n",
        );

        assert_eq!(asks_about(&repository), Vec::new());
    }

    #[test]
    fn leaves_out_a_deleted_file() {
        let repository = merge_stopped_on_a_conflict();
        fs::remove_file(repository.repo_path().join("file.txt")).unwrap();

        assert_eq!(asks_about(&repository), Vec::new());
    }

    #[test]
    fn leaves_out_a_link_whose_target_reads_like_a_conflict() {
        let repository = merge_stopped_on_a_conflict();
        let file = repository.repo_path().join("file.txt");
        let target = fs::read_to_string(&file).unwrap();
        fs::remove_file(&file).unwrap();
        symlink(target, file).unwrap();

        assert_eq!(asks_about(&repository), Vec::new());
    }
}

#[test]
fn stages_what_each_file_holds() {
    let paths = ["a", "b", "c", "d"];
    let repository = conflicted_files(&paths);
    repository.write("a", "first");
    fs::remove_file(repository.repo_path().join("b")).unwrap();
    repository.write("c", "third");
    repository.write("d", "fourth");

    mark(&repository, &confirm(&repository, &paths)).unwrap();

    assert!(!is_conflicted(&repository));
    assert_eq!(
        ["a", "c", "d"].map(|path| repository.staged_content(path)),
        ["first", "third", "fourth"]
    );
    assert_eq!(repository.paths_staged_over_head(), paths);
}

#[test]
fn resolves_a_name_that_is_not_utf8() {
    let repository = conflicted_under_a_name_that_is_not_utf8();

    mark(&repository, &confirm(&repository, &[NOT_UTF8])).unwrap();

    assert!(!is_conflicted(&repository));
}

#[test]
fn stages_what_the_files_filter_makes_of_it() {
    let repository = merge_stopped_on_a_conflict();
    repository.write(".gitattributes", "file.txt filter=upper\n");
    repository.set_config(&[("filter.upper.clean", "tr a-z A-Z")]);
    repository.write("file.txt", "chosen text");

    mark_file_txt(&repository);

    assert_eq!(repository.staged_content("file.txt"), "CHOSEN TEXT");
    repository.assert_file_content("file.txt", "chosen text");
}

#[test]
fn stages_a_file_in_another_encoding_as_utf_8() {
    let repository = merge_stopped_on_a_conflict();
    repository.write(
        ".gitattributes",
        "file.txt working-tree-encoding=ISO-8859-1\n",
    );
    repository.write("file.txt", b"caf\xe9\n");

    mark_file_txt(&repository);

    assert_eq!(repository.staged_content("file.txt"), "café\n");
}

#[test]
fn stages_an_executable_file_as_one_where_the_disk_cannot_tell() {
    let repository = merge_stopped_on_a_conflict();
    record_every_side_as(&repository, 0o100_755);
    repository.set_config(&[("core.fileMode", "false")]);
    repository.write("file.txt", "chosen");

    mark_file_txt(&repository);

    assert_eq!(repository.staged_mode("file.txt"), 0o100_755);
}

mod a_link {
    use super::*;

    const LINK: u32 = 0o120_000;

    #[test]
    fn stages_its_target_without_the_files_filter() {
        let repository = merge_stopped_on_a_conflict();
        record_every_side_as(&repository, LINK);
        let file = repository.repo_path().join("file.txt");
        fs::remove_file(&file).unwrap();
        symlink("missing target", file).unwrap();
        repository.write(".gitattributes", "file.txt filter=upper\n");
        repository.set_config(&[("filter.upper.clean", "tr a-z A-Z")]);

        mark_file_txt(&repository);

        assert_eq!(repository.staged_content("file.txt"), "missing target");
        assert_eq!(repository.staged_mode("file.txt"), LINK);
    }

    #[test]
    fn stages_a_link_where_the_disk_holds_its_target_in_a_file() {
        let repository = merge_stopped_on_a_conflict();
        record_every_side_as(&repository, LINK);
        repository.set_config(&[("core.symlinks", "false")]);
        repository.write("file.txt", "target");

        mark_file_txt(&repository);

        assert_eq!(repository.staged_content("file.txt"), "target");
        assert_eq!(repository.staged_mode("file.txt"), LINK);
    }
}

#[test]
fn stages_a_file_that_took_the_place_of_a_link() {
    let repository = merge_stopped_on_a_conflict();
    record_every_side_as(&repository, 0o120_000);
    repository.write("file.txt", "a file now");

    mark_file_txt(&repository);

    assert_eq!(repository.staged_content("file.txt"), "a file now");
    assert_eq!(repository.staged_mode("file.txt"), 0o100_644);
}

mod once_something_changed_since_the_user_confirmed {
    use super::*;

    #[test]
    fn stages_none_of_the_files() {
        let repository = conflicted_files(&["a", "b"]);
        let confirmation = confirm(&repository, &["a", "b"]);
        repository.write("b", "a later edit");

        let refused = mark(&repository, &confirmation).unwrap_err();

        assert_eq!(refused.code, Code::ConflictChanged);
        let conflicts = repository
            .repo()
            .index()
            .unwrap()
            .conflicts()
            .unwrap()
            .count();
        assert_eq!(conflicts, 2);
    }

    #[test]
    fn refuses_a_file_edited_while_another_writer_held_the_repository() {
        let repository = merge_stopped_on_a_conflict();
        let confirmation = confirm(&repository, &["file.txt"]);

        let refused = repository
            .act_while_another_writer(
                |_| (),
                |_, ()| repository.write("file.txt", "a later edit"),
                || mark(&repository, &confirmation),
            )
            .unwrap_err();

        assert_eq!(refused.code, Code::ConflictChanged);
        assert!(is_conflicted(&repository));
    }

    #[test]
    fn refuses_a_file_replaced_by_a_copy_of_it() {
        let repository = merge_stopped_on_a_conflict();
        let confirmation = confirm(&repository, &["file.txt"]);
        let [file, copy] = ["file.txt", "copy"].map(|name| repository.repo_path().join(name));
        fs::copy(&file, &copy).unwrap();
        fs::rename(copy, file).unwrap();

        let refused = mark(&repository, &confirmation).unwrap_err();

        assert_eq!(refused.code, Code::ConflictChanged);
        assert!(is_conflicted(&repository));
    }

    #[test]
    fn refuses_a_file_git_is_told_not_to_merge() {
        let repository = merge_stopped_on_a_conflict();
        let confirmation = confirm(&repository, &["file.txt"]);
        repository.write(".gitattributes", "file.txt -merge\n");

        let refused = mark(&repository, &confirmation).unwrap_err();

        assert_eq!(refused.code, Code::ConflictChanged);
    }

    #[test]
    fn leaves_an_edit_made_after_the_merge_was_aborted_unstaged() {
        let repository = merge_stopped_on_a_conflict();
        let confirmation = confirm(&repository, &["file.txt"]);
        merge::abort(&repository.repo(), on_path).unwrap();
        repository.write("file.txt", "unrelated edit");

        let refused = mark(&repository, &confirmation).unwrap_err();

        assert_eq!(refused.code, Code::NotConflicted);
        assert_eq!(repository.staged_content("file.txt"), "main content");
        repository.assert_file_content("file.txt", "unrelated edit");
    }
}
