use std::fmt::Write as _;
use trunk_git::diff::DiffRequestOptions;
use trunk_lib::file_diff::{DiffOrigin, DiffStatus};

use crate::common::context::TestContext;
use crate::diff::fixtures::commits::{head_and_parent, head_oid};

/// The fixture shape from doc-44's "ts: rename a file and edit one line":
/// a file moved to a new path with one line changed. Git reports it as one
/// renamed delta at ~80% similarity; without pairing libgit2 reports
/// two unrelated deltas and the file list misstates what happened.
fn renamed_with_one_edit() -> TestContext {
    let original = (1..=20).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "export const value{n} = {n};");
        out
    });
    let edited = original.replace(
        "export const value7 = 7;",
        "export const value7 = 7 + offset;",
    );

    TestContext::builder()
        .with_file("util.ts", &original)
        .with_commit("add util.ts")
        .with_removed_file("util.ts")
        .with_file("math-util.ts", &edited)
        .with_commit("ts: rename a file and edit one line")
        .build()
}

fn renamed_without_an_edit() -> TestContext {
    let content = (1..=20).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "export const value{n} = {n};");
        out
    });

    TestContext::builder()
        .with_file("util.ts", &content)
        .with_commit("add util.ts")
        .with_removed_file("util.ts")
        .with_file("renamed.ts", &content)
        .with_commit("rename with no edit")
        .build()
}

#[test]
fn renamed_file_lists_as_one_entry_naming_both_paths() {
    let ctx = renamed_with_one_edit();
    let oid = head_oid(&ctx);

    let files = ctx
        .list_commit_files(&oid)
        .expect("list_commit_files failed");

    assert_eq!(
        files.len(),
        1,
        "expected one renamed entry, got {:?}",
        files
            .iter()
            .map(|f| (&f.path, &f.status))
            .collect::<Vec<_>>()
    );
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].path, "math-util.ts");
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));
}

/// Many moves are paired in parts, which leaves the diff's own order behind.
#[test]
fn a_commit_moving_many_files_lists_them_in_path_order() {
    let moves: Vec<[String; 3]> = (0..120)
        .map(|n| {
            [
                format!("old/{n:03}.txt"),
                format!("new/{n:03}.txt"),
                format!("{n}\n").repeat(20),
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
    let ctx = repo.with_commit("move them").build();

    let files = ctx.list_commit_files(&head_oid(&ctx)).unwrap();

    let listed: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
    let mut expected = vec!["aside.txt"];
    expected.extend(moves.iter().map(|[_, new, _]| new.as_str()));
    expected.push("new/edited.txt");
    assert_eq!(listed, expected);
}

#[test]
fn renamed_file_diff_shows_only_the_changed_line() {
    let ctx = renamed_with_one_edit();
    let oid = head_oid(&ctx);

    let files = ctx
        .diff_commit_file(&oid, "math-util.ts")
        .expect("diff_commit_file failed");

    assert_eq!(files.len(), 1, "expected one renamed entry");
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));

    let changed: Vec<&str> = files[0]
        .hunks
        .iter()
        .flat_map(|h| &h.lines)
        .filter(|l| matches!(l.origin, DiffOrigin::Add | DiffOrigin::Delete))
        .map(|l| l.content.trim())
        .collect();

    assert_eq!(
        changed,
        vec![
            "export const value7 = 7;",
            "export const value7 = 7 + offset;"
        ],
        "a renamed file must diff against its old path, not against nothing"
    );
}

#[test]
fn pure_rename_has_no_hunks() {
    let content = (1..=20).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "export const value{n} = {n};");
        out
    });

    let ctx = TestContext::builder()
        .with_file("util.ts", &content)
        .with_commit("add util.ts")
        .with_removed_file("util.ts")
        .with_file("renamed.ts", &content)
        .with_commit("rename with no edit")
        .build();
    let oid = head_oid(&ctx);

    let files = ctx
        .list_commit_files(&oid)
        .expect("list_commit_files failed");
    assert_eq!(files.len(), 1, "expected one renamed entry");
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));

    let diffed = ctx
        .diff_commit_file(&oid, "renamed.ts")
        .expect("diff_commit_file failed");
    assert_eq!(diffed.len(), 1);
    assert!(
        diffed[0].hunks.is_empty(),
        "a pure rename changes no content, so it has no hunks"
    );
}

#[test]
fn a_version_of_a_file_renamed_without_an_edit_shows_the_whole_file() {
    let ctx = renamed_without_an_edit();
    let oid = head_oid(&ctx);
    let whole = DiffRequestOptions {
        show_full_file: true,
        ..Default::default()
    };

    let version = ctx
        .file_version(&oid, "renamed.ts", &whole)
        .expect("file_version failed");

    assert_eq!(version.len(), 1);
    assert_eq!(version[0].status, DiffStatus::Renamed);
    assert_eq!(version[0].old_path.as_deref(), Some("util.ts"));
    let lines: Vec<_> = version[0].hunks.iter().flat_map(|h| &h.lines).collect();
    assert_eq!(lines.len(), 20, "every line of the file the commit left");
    assert!(
        lines.iter().all(|line| line.origin == DiffOrigin::Context),
        "the commit changed none of them"
    );
    assert_eq!(lines[19].content, "export const value20 = 20;\n");
    assert_eq!(
        (lines[19].old_lineno, lines[19].new_lineno),
        (Some(20), Some(20))
    );
    let repo = git2::Repository::open(ctx.repo_path()).unwrap();
    let kept = repo
        .head()
        .unwrap()
        .peel_to_tree()
        .unwrap()
        .get_path(std::path::Path::new("renamed.ts"))
        .unwrap()
        .id()
        .to_string();
    assert_eq!(
        (version[0].old_id.as_deref(), version[0].new_id.as_deref()),
        (Some(kept.as_str()), Some(kept.as_str())),
        "the credit compares these with the version it reads"
    );
}

#[test]
fn a_version_read_by_its_hunks_shows_a_rename_without_an_edit_as_no_change() {
    let ctx = renamed_without_an_edit();
    let oid = head_oid(&ctx);

    let version = ctx
        .file_version(&oid, "renamed.ts", &DiffRequestOptions::default())
        .expect("file_version failed");

    assert!(
        version[0].hunks.is_empty(),
        "without a full-file read, a rename changes no line to show"
    );
}

#[test]
fn a_version_of_an_edited_file_is_the_commits_diff_of_it() {
    let ctx = renamed_with_one_edit();
    let oid = head_oid(&ctx);
    let whole = DiffRequestOptions {
        show_full_file: true,
        ..Default::default()
    };
    let path = ctx.list_commit_files(&oid).unwrap()[0].path.clone();

    let version = ctx.file_version(&oid, &path, &whole).unwrap();

    assert_eq!(
        version,
        ctx.diff_commit_file_with_options(&oid, &path, &whole)
            .unwrap()
    );
}

/// The builder replays a commit's index edits in declaration order. Removing a
/// path and writing it again in one commit is a rewrite, and applying every
/// removal last would drop the file from the tree while leaving it on disk.
#[test]
fn rewriting_a_removed_path_in_one_commit_keeps_the_file() {
    let ctx = TestContext::builder()
        .with_file("keep.txt", "v1\n")
        .with_commit("add keep.txt")
        .with_removed_file("keep.txt")
        .with_file("keep.txt", "v2\n")
        .with_commit("rewrite keep.txt")
        .build();

    let repo = ctx.repo();
    let tree = repo.head().unwrap().peel_to_tree().unwrap();
    let entry = tree
        .get_path(std::path::Path::new("keep.txt"))
        .expect("the rewritten file must be in the commit");
    let blob = repo.find_blob(entry.id()).unwrap();

    assert_eq!(blob.content(), b"v2\n");
}

/// Detection must reach every surface that shows or counts a diff, not only the
/// commit listing. Reading an unpaired diff at any one call site leaves the
/// rest green, which is how a staging defect shipped under a full suite: these
/// pin the compare and staged paths against that.
#[test]
fn compare_lists_a_rename_as_one_entry() {
    let ctx = renamed_with_one_edit();
    let (base_oid, head_oid) = head_and_parent(&ctx);

    let files = ctx
        .list_compare_files(Some(&base_oid), &head_oid)
        .expect("list_compare_files failed");

    assert_eq!(files.len(), 1, "expected one renamed entry");
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));
}

#[test]
fn comparing_a_renamed_file_diffs_only_the_changed_line() {
    let ctx = renamed_with_one_edit();
    let (base_oid, head_oid) = head_and_parent(&ctx);

    let files = ctx
        .diff_compare_file(Some(&base_oid), &head_oid, "math-util.ts")
        .expect("diff_compare_file failed");

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].status, DiffStatus::Renamed);
    assert_eq!(files[0].old_path.as_deref(), Some("util.ts"));

    let changed = files[0]
        .hunks
        .iter()
        .flat_map(|h| &h.lines)
        .filter(|l| matches!(l.origin, DiffOrigin::Add | DiffOrigin::Delete))
        .count();
    assert_eq!(changed, 2, "one line replaced, so one delete and one add");
}

/// A rename collapses to the lines actually edited: 1 insertion and 1 deletion,
/// not the 20 the file holds. `git show --stat` reports the same.
#[test]
fn compare_stats_count_a_rename_as_its_edit_only() {
    let ctx = renamed_with_one_edit();
    let (base_oid, head_oid) = head_and_parent(&ctx);

    let stat = ctx
        .compare_stat(Some(&base_oid), &head_oid)
        .expect("compare_stat failed");

    assert_eq!(stat.files_changed, 1);
    assert_eq!(stat.insertions, 1);
    assert_eq!(stat.deletions, 1);
}
