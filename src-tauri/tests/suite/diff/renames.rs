mod renamed_files;

use trunk_git::diff::DiffRequestOptions;
use trunk_git::file_stat::FileStat;
use trunk_git::status::Change;

use crate::common::context::TestContext;
use crate::diff::fixtures::commits::{head_and_parent, head_oid};
use crate::diff::fixtures::contents::content_id;
use crate::diff::fixtures::drawn::{drawn, drawn_changes};
use renamed_files::{moved_to, renamed_with_one_edit, renamed_without_an_edit, twenty_values};

const THE_ONE_EDIT: &str = "-export const value7 = 7;\n+export const value7 = 7 + offset;\n";

#[test]
fn renamed_file_lists_as_one_entry_naming_both_paths() {
    let context = renamed_with_one_edit();
    let oid = head_oid(&context);

    let files = context.list_commit_files(&oid).unwrap();

    assert_eq!(files, [moved_to("math-util.ts")]);
}

/// Many moves are paired in parts, which leaves the diff's own order behind.
#[test]
fn a_commit_moving_many_files_lists_them_in_path_order() {
    let moves: Vec<[String; 3]> = (0..120)
        .map(|number| {
            [
                format!("old/{number:03}.txt"),
                format!("new/{number:03}.txt"),
                format!("{number}\n").repeat(20),
            ]
        })
        .collect();
    let mut repo = TestContext::builder();
    repo.with_file("new/edited.txt", "1\n");
    for [old, _, contents] in &moves {
        repo.with_file(old, contents);
    }
    repo.with_commit("before")
        .with_file("new/edited.txt", "2\n")
        .with_file("aside.txt", "1\n");
    for [old, new, contents] in &moves {
        repo.with_removed_file(old).with_file(new, contents);
    }
    let context = repo.with_commit("move them").build();

    let files = context.list_commit_files(&head_oid(&context)).unwrap();

    let listed: Vec<_> = files.iter().map(|file| file.path.as_bytes()).collect();
    let mut expected = vec![b"aside.txt".as_slice()];
    expected.extend(moves.iter().map(|[_, new, _]| new.as_bytes()));
    expected.push(b"new/edited.txt");
    assert_eq!(listed, expected);
}

#[test]
fn renamed_file_diff_shows_only_the_changed_line() {
    let context = renamed_with_one_edit();
    let oid = head_oid(&context);

    let file = context
        .diff_commit_file(&oid, "math-util.ts")
        .expect("diff_commit_file failed");

    assert_eq!(file.status, Some(Change::Renamed));
    assert_eq!(file.old_path.text.as_deref(), Some("util.ts"));

    assert_eq!(drawn_changes(&file), THE_ONE_EDIT);
}

#[test]
fn a_file_renamed_without_an_edit_lists_as_one_entry() {
    let context = renamed_without_an_edit();

    let files = context.list_commit_files(&head_oid(&context)).unwrap();

    assert_eq!(files, [moved_to("renamed.ts")]);
}

#[test]
fn a_file_renamed_without_an_edit_shows_no_change() {
    let context = renamed_without_an_edit();

    let file = context
        .diff_commit_file(&head_oid(&context), "renamed.ts")
        .unwrap();

    assert_eq!(drawn(&file), "");
}

mod a_version_of_a_file_renamed_without_an_edit {
    use super::*;

    const WHOLE: DiffRequestOptions = DiffRequestOptions {
        context_lines: 3,
        ignore_whitespace: false,
        show_full_file: true,
    };

    #[test]
    fn names_the_path_it_was_moved_from() {
        let context = renamed_without_an_edit();

        let version = context
            .file_version(&head_oid(&context), "renamed.ts", &WHOLE)
            .unwrap();

        assert_eq!(version.status, Some(Change::Renamed));
        assert_eq!(version.old_path.text.as_deref(), Some("util.ts"));
    }

    #[test]
    fn shows_the_whole_file_unchanged() {
        let context = renamed_without_an_edit();

        let version = context
            .file_version(&head_oid(&context), "renamed.ts", &WHOLE)
            .unwrap();

        let unchanged: String = twenty_values()
            .lines()
            .flat_map(|line| [" ", line, "\n"])
            .collect();
        assert_eq!(drawn(&version), unchanged);
    }

    #[test]
    fn numbers_each_line_alike_on_both_sides() {
        let context = renamed_without_an_edit();

        let version = context
            .file_version(&head_oid(&context), "renamed.ts", &WHOLE)
            .unwrap();

        let numbers: Vec<_> = version
            .hunks
            .iter()
            .flat_map(|hunk| &hunk.lines)
            .map(|line| (line.old_lineno, line.new_lineno))
            .collect();
        let expected: Vec<_> = (1..=20).map(|n| (Some(n), Some(n))).collect();
        assert_eq!(numbers, expected);
    }

    #[test]
    fn names_the_committed_content_on_both_sides() {
        let context = renamed_without_an_edit();

        let version = context
            .file_version(&head_oid(&context), "renamed.ts", &WHOLE)
            .unwrap();

        let kept = Some(content_id(twenty_values().as_bytes()));
        assert_eq!((version.old_id, version.new_id), (kept, kept));
    }
}

#[test]
fn a_version_read_by_its_hunks_shows_a_rename_without_an_edit_as_no_change() {
    let context = renamed_without_an_edit();
    let oid = head_oid(&context);

    let version = context
        .file_version(&oid, "renamed.ts", &DiffRequestOptions::default())
        .expect("file_version failed");

    assert!(
        version.hunks.is_empty(),
        "without a full-file read, a rename changes no line to show"
    );
}

#[test]
fn a_version_of_an_edited_file_is_the_commits_diff_of_it() {
    let context = renamed_with_one_edit();
    let oid = head_oid(&context);
    let whole = DiffRequestOptions {
        show_full_file: true,
        ..Default::default()
    };
    let path = "math-util.ts";

    let version = context.file_version(&oid, path, &whole).unwrap();

    assert_eq!(
        version,
        context
            .diff_commit_file_with_options(&oid, path, &whole)
            .unwrap()
    );
}

/// The builder replays a commit's index edits in declaration order. Removing a
/// path and writing it again in one commit is a rewrite, and applying every
/// removal last would drop the file from the tree while leaving it on disk.
#[test]
fn rewriting_a_removed_path_in_one_commit_keeps_the_file() {
    let context = TestContext::builder()
        .with_file("keep.txt", "v1\n")
        .with_commit("add keep.txt")
        .with_removed_file("keep.txt")
        .with_file("keep.txt", "v2\n")
        .with_commit("rewrite keep.txt")
        .build();

    let repo = context.repo();
    let tree = repo.head().unwrap().peel_to_tree().unwrap();
    let entry = tree
        .get_name("keep.txt")
        .expect("the rewritten file must be in the commit");
    let blob = repo.find_blob(entry.id()).unwrap();

    assert_eq!(blob.content(), b"v2\n");
}

#[test]
fn compare_lists_a_rename_as_one_entry() {
    let context = renamed_with_one_edit();
    let (base_oid, head_oid) = head_and_parent(&context);

    let files = context
        .list_compare_files(Some(&base_oid), &head_oid)
        .unwrap();

    assert_eq!(files, [moved_to("math-util.ts")]);
}

#[test]
fn comparing_a_renamed_file_diffs_only_the_changed_line() {
    let context = renamed_with_one_edit();
    let (base_oid, head_oid) = head_and_parent(&context);

    let file = context
        .diff_compare_file(Some(&base_oid), &head_oid, "math-util.ts")
        .expect("diff_compare_file failed");

    assert_eq!(file.status, Some(Change::Renamed));
    assert_eq!(file.old_path.text.as_deref(), Some("util.ts"));

    assert_eq!(drawn_changes(&file), THE_ONE_EDIT);
}

#[test]
fn compare_stats_count_a_rename_as_its_edit_only() {
    let context = renamed_with_one_edit();
    let (base_oid, head_oid) = head_and_parent(&context);

    let stat = context.compare_stat(Some(&base_oid), &head_oid).unwrap();

    assert_eq!(
        stat,
        [FileStat {
            path: "math-util.ts".into(),
            insertions: 1,
            deletions: 1
        }]
    );
}
