use std::fs;
use std::fs::Permissions;
use std::os::unix::fs::{PermissionsExt as _, symlink};

use git2::Repository;

use super::actions::{discard_hunk, discard_hunk_shown_with, discard_these_lines};
use super::hunks::{unstaged_hunk, unstaged_hunk_shown_with, with_context};
use super::on_disk::{index_paths, write_executable};
use crate::diff::DiffRequestOptions;
use crate::error::Code;
use crate::shown_hunk::ShownHunk;
use crate::staging::{LineSelection, discard_lines};
use crate::status::{WorkingTree, working_tree};
use crate::test_lines::numbered;
use crate::test_repo::{
    code, commit_files, fixture, replace_with_a_directory, stage_path, staged_text,
};

#[test]
fn discarding_an_untracked_file_cannot_delete_a_new_child_with_the_same_contents() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("item"), "new\n").unwrap();
    let shown = unstaged_hunk(&repo, "item", 0);
    replace_with_a_directory(&repo, "item");

    let refused = discard_hunk(&repo, "item", &shown);

    assert_eq!(refused, Err(Code::StaleHunk));
    assert_eq!(fs::read(dir.path().join("item/nested")).unwrap(), b"new\n");
}

#[test]
fn discarding_a_hunk_takes_its_lines_alone_out_of_the_working_tree() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
    let first = unstaged_hunk(&repo, "a", 0);

    discard_hunk(&repo, "a", &first).unwrap();

    assert_eq!(
        (
            fs::read_to_string(dir.path().join("a")).unwrap(),
            staged_text(&repo, "a")
        ),
        (numbered(&[29]), numbered(&[]))
    );
}

#[test]
fn discarding_one_line_of_a_hunk_takes_that_line_alone_out_of_the_working_tree() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\nthree\n"))]);
    let path = dir.path().join("a");
    fs::write(&path, "one\nTWO\ntwo and a half\nthree\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    discard_these_lines(&repo, "a", &only, &["+two and a half\n"]).unwrap();

    assert_eq!(fs::read_to_string(path).unwrap(), "one\nTWO\nthree\n");
}

#[test]
fn discarding_a_hunk_after_a_line_was_inserted_above_it_discards_that_hunk() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    let path = dir.path().join("a");
    fs::write(&path, numbered(&[10, 25])).unwrap();
    let second = unstaged_hunk(&repo, "a", 1);
    let with_a_line_above = |text: String| format!("inserted\n{text}");
    fs::write(&path, with_a_line_above(numbered(&[10, 25]))).unwrap();

    discard_hunk(&repo, "a", &second).unwrap();

    assert_eq!(
        fs::read_to_string(path).unwrap(),
        with_a_line_above(numbered(&[10]))
    );
}

#[test]
fn discarding_a_hunk_shown_with_wide_context_discards_every_change_in_it() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    let path = dir.path().join("a");
    fs::write(&path, numbered(&[2, 29])).unwrap();
    let shown = unstaged_hunk_shown_with(&with_context(20), &repo, "a", 0);

    discard_hunk_shown_with(&with_context(20), &repo, "a", &shown).unwrap();

    assert_eq!(fs::read_to_string(path).unwrap(), numbered(&[]));
}

#[test]
fn discarding_a_hunk_brings_back_the_bytes_that_are_not_utf8() {
    let (dir, repo) = fixture();
    let path = dir.path().join("a");
    fs::write(&path, b"one\n\xff\xfe\n").unwrap();
    stage_path(&repo, "a");
    commit_files(&repo, &[]);
    fs::write(&path, "one\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    discard_hunk(&repo, "a", &only).unwrap();

    assert_eq!(fs::read(path).unwrap(), b"one\n\xff\xfe\n");
}

#[test]
fn discarding_the_only_hunk_of_a_file_git_writes_with_other_line_endings_leaves_it_unchanged() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
    repo.config()
        .unwrap()
        .set_bool("core.autocrlf", true)
        .unwrap();
    fs::write(dir.path().join("a"), "one\nedited\n").unwrap();
    let shown = unstaged_hunk(&repo, "a", 0);

    discard_hunk(&repo, "a", &shown).unwrap();

    assert_eq!(
        (
            fs::read_to_string(dir.path().join("a")).unwrap(),
            working_tree(&repo).unwrap()
        ),
        ("one\r\ntwo\r\n".to_owned(), WorkingTree::default())
    );
}

#[test]
fn discarding_a_hunk_leaves_the_files_whose_names_the_name_would_match_as_a_pattern() {
    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[("a[1]", Some("committed\n")), ("a1", Some("committed\n"))],
    );
    fs::write(dir.path().join("a[1]"), "edited\n").unwrap();
    fs::write(dir.path().join("a1"), "edited\n").unwrap();
    let shown = unstaged_hunk(&repo, "a[1]", 0);

    discard_hunk(&repo, "a[1]", &shown).unwrap();

    assert_eq!(
        ["a[1]", "a1"].map(|name| fs::read_to_string(dir.path().join(name)).unwrap()),
        ["committed\n", "edited\n"]
    );
}

#[test]
fn bringing_back_an_unterminated_last_line_above_a_kept_line_ends_it() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo"))]);
    let path = dir.path().join("a");
    fs::write(&path, "one\nTWO\n").unwrap();
    let shown = unstaged_hunk(&repo, "a", 0);

    discard_these_lines(&repo, "a", &shown, &["-two"]).unwrap();

    assert_eq!(fs::read_to_string(path).unwrap(), "one\ntwo\nTWO\n");
}

#[test]
fn discarding_an_untracked_executable_removes_only_that_file() {
    let (dir, repo) = fixture();
    write_executable(dir.path(), "tool", "#!/bin/sh\n");
    let shown = unstaged_hunk(&repo, "tool", 0);

    discard_hunk(&repo, "tool", &shown).unwrap();

    assert!(!dir.path().join("tool").exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn discarding_an_untracked_link_leaves_its_target_alone() {
    let (dir, repo) = fixture();
    let link = dir.path().join("link");
    let target = dir.path().join("target");
    fs::write(&target, "keep\n").unwrap();
    symlink("target", &link).unwrap();
    let shown = unstaged_hunk(&repo, "link", 0);

    discard_hunk(&repo, "link", &shown).unwrap();

    assert!(!link.is_symlink());
    assert_eq!(fs::read(target).unwrap(), b"keep\n");
}

#[test]
fn discarding_one_line_keeps_a_replacement_with_the_same_contents() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("notes", Some("base\n"))]);
    let path = dir.path().join("notes");
    let replacement = dir.path().join("saved");
    let draft = "base\nfirst\nsecond\n";
    fs::write(&path, draft).unwrap();
    fs::write(&replacement, draft).unwrap();
    let shown = unstaged_hunk(&repo, "notes", 0);

    let result = discard_lines(
        &repo,
        &"notes".into(),
        |hunk| {
            fs::rename(&replacement, &path).unwrap();
            ShownHunk::of(&shown).matches(hunk)
        },
        LineSelection::Lines(&[1]),
        &DiffRequestOptions::default(),
    );

    assert_eq!(fs::read_to_string(path).unwrap(), draft);
    assert_eq!(code(result), Err(Code::StaleHunk));
}

#[test]
fn discarding_a_hunk_keeps_private_access_and_the_working_executable_bit() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("script", Some("run\n"))]);
    repo.config()
        .unwrap()
        .set_bool("core.filemode", false)
        .unwrap();
    let script = dir.path().join("script");
    fs::write(&script, "run\necho draft\n").unwrap();
    fs::set_permissions(&script, Permissions::from_mode(0o700)).unwrap();
    let shown = unstaged_hunk(&repo, "script", 0);

    discard_hunk(&repo, "script", &shown).unwrap();

    assert_eq!(fs::read(&script).unwrap(), b"run\n");
    assert_eq!(
        fs::metadata(script).unwrap().permissions().mode() & 0o777,
        0o700
    );
}

#[test]
fn restoring_a_deleted_hunk_uses_the_working_tree_that_showed_it() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("notes", Some("staged\n"))]);
    fs::remove_file(dir.path().join("notes")).unwrap();
    let active = tempfile::tempdir().unwrap();
    repo.set_workdir(active.path(), false).unwrap();
    let shown = unstaged_hunk(&repo, "notes", 0);

    discard_hunk(&repo, "notes", &shown).unwrap();

    assert!(!dir.path().join("notes").exists());
    assert_eq!(fs::read(active.path().join("notes")).unwrap(), b"staged\n");
}

#[test]
fn discarding_one_line_keeps_filters_and_leaves_no_draft_in_git() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[(".gitattributes", Some("*.txt text eol=crlf\n"))]);
    let path = dir.path().join("draft.txt");
    fs::write(&path, "private\r\nkeep\r\n").unwrap();
    let shown = unstaged_hunk(&repo, "draft.txt", 0);

    discard_these_lines(&repo, "draft.txt", &shown, &["+private\n"]).unwrap();

    assert_eq!(fs::read(path).unwrap(), b"keep\r\n");
    let disk = Repository::open(dir.path()).unwrap();
    let stored = |bytes| {
        disk.odb()
            .unwrap()
            .exists(git2::Oid::hash_object(git2::ObjectType::Blob, bytes).unwrap())
    };
    assert!(!stored(b"private\nkeep\n"));
    assert!(!stored(b"keep\n"));
    assert_eq!(index_paths(&disk), [".gitattributes"]);
}

#[test]
fn discarding_part_of_an_untracked_file_keeps_the_other_lines() {
    let (dir, repo) = fixture();
    let path = dir.path().join("notes");
    fs::write(&path, "first\nsecond\n").unwrap();
    let shown = unstaged_hunk(&repo, "notes", 0);

    discard_these_lines(&repo, "notes", &shown, &["+first\n"]).unwrap();

    assert_eq!(fs::read(path).unwrap(), b"second\n");
}

#[test]
fn discarding_an_untracked_file_uses_gits_cleaned_content() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join(".gitattributes"), "*.txt text\n").unwrap();
    let path = dir.path().join("notes.txt");
    fs::write(&path, "shown\r\n").unwrap();
    let shown = unstaged_hunk(&repo, "notes.txt", 0);
    assert_eq!(shown.lines[0].content, b"shown\n");

    discard_hunk(&repo, "notes.txt", &shown).unwrap();

    assert!(!path.exists());
}

#[test]
fn discarding_an_untracked_file_keeps_a_replacement_saved_after_the_hunk_matched() {
    let (dir, repo) = fixture();
    let path = dir.path().join("notes");
    let replacement = dir.path().join("saved");
    fs::write(&path, "shown\n").unwrap();
    fs::write(&replacement, "editor save\n").unwrap();
    let shown = unstaged_hunk(&repo, "notes", 0);

    let result = discard_lines(
        &repo,
        &"notes".into(),
        |hunk| {
            let matches = ShownHunk::of(&shown).matches(hunk);
            fs::rename(&replacement, &path).unwrap();

            matches
        },
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    );

    assert_eq!(
        (code(result), fs::read_to_string(path).ok()),
        (Err(Code::StaleHunk), Some("editor save\n".to_owned()))
    );
}

#[test]
fn a_replacement_with_identical_text_is_still_a_different_file() {
    let (dir, repo) = fixture();
    let path = dir.path().join("notes");
    let replacement = dir.path().join("saved");
    fs::write(&path, "shown\n").unwrap();
    fs::write(&replacement, "shown\n").unwrap();
    let shown = unstaged_hunk(&repo, "notes", 0);

    let result = discard_lines(
        &repo,
        &"notes".into(),
        |hunk| {
            fs::rename(&replacement, &path).unwrap();
            ShownHunk::of(&shown).matches(hunk)
        },
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    );

    assert_eq!(code(result), Err(Code::StaleHunk));
    assert_eq!(fs::read(path).unwrap(), b"shown\n");
}

#[test]
fn retrying_an_interrupted_discard_points_to_the_recovered_file_and_keeps_both() {
    let (dir, repo) = fixture();
    let path = dir.path().join("notes");
    fs::write(&path, "new\n").unwrap();
    let shown = unstaged_hunk(&repo, "notes", 0);
    let key = git2::Oid::hash_object(git2::ObjectType::Blob, b"notes").unwrap();
    let recovery = format!(".trunk-discard-{key}");
    fs::create_dir(dir.path().join(&recovery)).unwrap();
    let saved = format!("{recovery}/original");
    fs::write(dir.path().join(&saved), "previous\n").unwrap();

    let error = discard_lines(
        &repo,
        &"notes".into(),
        |hunk| ShownHunk::of(&shown).matches(hunk),
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    )
    .unwrap_err();

    assert_eq!(error.code, Code::LineApplyFailed);
    assert!(error.message.contains(&saved));
    assert_eq!(fs::read(path).unwrap(), b"new\n");
    assert_eq!(fs::read(dir.path().join(saved)).unwrap(), b"previous\n");
}

#[test]
fn discarding_an_untracked_file_does_not_follow_a_renamed_parent() {
    let (dir, repo) = fixture();
    let parent = dir.path().join("drafts");
    let moved = dir.path().join("saved");
    fs::create_dir(&parent).unwrap();
    fs::write(parent.join("notes"), "shown\n").unwrap();
    let shown = unstaged_hunk(&repo, "drafts/notes", 0);

    let result = discard_lines(
        &repo,
        &"drafts/notes".into(),
        |hunk| {
            let matches = ShownHunk::of(&shown).matches(hunk);
            fs::rename(&parent, &moved).unwrap();

            matches
        },
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    );

    assert_eq!(code(result), Err(Code::StaleHunk));
    assert_eq!(fs::read(moved.join("notes")).unwrap(), b"shown\n");
}

#[test]
fn discarding_a_hunk_of_a_file_changed_since_shown_refuses_it_and_leaves_the_file() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("hello\n"))]);
    fs::write(dir.path().join("a"), "changed\n").unwrap();
    let shown = unstaged_hunk(&repo, "a", 0);
    fs::write(dir.path().join("a"), "changed again\n").unwrap();

    let refused = discard_hunk(&repo, "a", &shown);

    assert_eq!(
        (refused, fs::read_to_string(dir.path().join("a")).unwrap()),
        (Err(Code::StaleHunk), "changed again\n".to_owned())
    );
}
