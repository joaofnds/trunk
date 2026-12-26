use std::fs;
use std::os::unix::fs::symlink;

use super::actions::{stage_hunk, stage_hunk_shown_with, stage_these_lines};
use super::hunks::{
    ignoring_whitespace, two_alike_blocks, unstaged_hunk, unstaged_hunk_shown_with, with_context,
};
use super::on_disk::{
    EXECUTABLE, index_paths, staged_bytes, staged_mode, staged_text, write_executable,
};
use crate::error::Code;
use crate::status::{Change, working_tree};
use crate::test_lines::numbered;
use crate::test_repo::{commit_files, conflict, file, fixture, mark_intent_to_add};

#[test]
fn staging_a_hunk_stages_its_lines_alone() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
    let first = unstaged_hunk(&repo, "a", 0);

    stage_hunk(&repo, "a", &first).unwrap();

    assert_eq!(staged_text(&repo, "a"), numbered(&[2]));
}

#[test]
fn staging_one_line_of_a_hunk_stages_that_line_alone() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
    fs::write(dir.path().join("a"), "one\ntwo\nthree\nfour\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_these_lines(&repo, "a", &only, &["+three\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\ntwo\nthree\n");
}

#[test]
fn staging_the_old_line_of_a_rewrite_alone_stages_its_deletion() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\nthree\n"))]);
    fs::write(dir.path().join("a"), "one\nTWO\nthree\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_these_lines(&repo, "a", &only, &["-two\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\nthree\n");
}

#[test]
fn staging_one_line_of_an_untracked_file_stages_that_line_alone() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("new"), "one\ntwo\nthree\n").unwrap();
    let only = unstaged_hunk(&repo, "new", 0);

    stage_these_lines(&repo, "new", &only, &["+one\n"]).unwrap();

    assert_eq!(staged_text(&repo, "new"), "one\n");
}

#[test]
fn staging_one_line_of_a_deleted_file_stages_that_lines_deletion_alone() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
    fs::remove_file(dir.path().join("a")).unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_these_lines(&repo, "a", &only, &["-one\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "two\n");
}

#[test]
fn staging_a_hunk_shown_without_whitespace_changes_stages_its_lines_alone() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    let edited = numbered(&[21]).replace("line 2\n", "line 2   \n");
    fs::write(dir.path().join("a"), edited).unwrap();
    let shown = unstaged_hunk_shown_with(&ignoring_whitespace(), &repo, "a", 0);

    stage_hunk_shown_with(&ignoring_whitespace(), &repo, "a", &shown).unwrap();

    assert_eq!(staged_text(&repo, "a"), numbered(&[21]));
}

#[test]
fn staging_a_hunk_beside_a_line_whose_spacing_changed_keeps_the_staged_spacing() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("if ready {\nrun()\n}\n"))]);
    fs::write(
        dir.path().join("a"),
        "if ready {\n    run()\n    stop()\n}\n",
    )
    .unwrap();
    let shown = unstaged_hunk_shown_with(&ignoring_whitespace(), &repo, "a", 0);

    stage_hunk_shown_with(&ignoring_whitespace(), &repo, "a", &shown).unwrap();

    assert_eq!(
        staged_text(&repo, "a"),
        "if ready {\nrun()\n    stop()\n}\n"
    );
}

#[test]
fn staging_a_hunk_shown_with_no_context_stages_it_in_its_place() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
    fs::write(dir.path().join("a"), "one\n").unwrap();
    let shown = unstaged_hunk_shown_with(&with_context(0), &repo, "a", 0);

    stage_hunk_shown_with(&with_context(0), &repo, "a", &shown).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\n");
}

#[test]
fn staging_the_hunk_of_an_untracked_file_stages_the_file() {
    let (dir, repo) = fixture();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub/new"), "new content\n").unwrap();
    let only = unstaged_hunk(&repo, "sub/new", 0);

    stage_hunk(&repo, "sub/new", &only).unwrap();

    assert_eq!(staged_text(&repo, "sub/new"), "new content\n");
}

macro_rules! stale_hunk_cases {
        ($($name:ident: $since:expr,)*) => {$(
            #[test]
            fn $name() {
                let (dir, repo) = fixture();
                commit_files(&repo, &[("a", Some("hello\n"))]);
                fs::write(dir.path().join("a"), "changed\n").unwrap();
                let shown = unstaged_hunk(&repo, "a", 0);
                fs::write(dir.path().join("a"), $since).unwrap();

                let refused = stage_hunk(&repo, "a", &shown);

                assert_eq!(
                    (refused, staged_text(&repo, "a")),
                    (Err(Code::StaleHunk), "hello\n".to_owned())
                );
            }
        )*};
    }

stale_hunk_cases! {
    staging_a_hunk_whose_lines_changed_since_shown_refuses_it: b"changed again\n",
    staging_a_hunk_of_a_file_left_clean_since_shown_refuses_it: b"hello\n",
    staging_a_hunk_of_a_file_turned_binary_since_shown_refuses_it: b"changed\0binary\n",
    staging_a_hunk_that_grew_since_shown_refuses_it: b"changed\nmore\n",
}

#[test]
fn staging_the_second_of_two_hunks_with_the_same_lines_stages_the_second() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&two_alike_blocks("old", "old")))]);
    fs::write(dir.path().join("a"), two_alike_blocks("new", "new")).unwrap();
    let second = unstaged_hunk(&repo, "a", 1);

    stage_hunk(&repo, "a", &second).unwrap();

    assert_eq!(staged_text(&repo, "a"), two_alike_blocks("old", "new"));
}

#[test]
fn staging_a_hunk_after_a_line_was_inserted_above_it_stages_that_hunk() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    fs::write(dir.path().join("a"), numbered(&[10, 25])).unwrap();
    let second = unstaged_hunk(&repo, "a", 1);
    let inserted = format!("inserted\n{}", numbered(&[10, 25]));
    fs::write(dir.path().join("a"), inserted).unwrap();

    stage_hunk(&repo, "a", &second).unwrap();

    assert_eq!(staged_text(&repo, "a"), numbered(&[25]));
}

#[test]
fn staging_the_hunk_of_a_file_marked_intent_to_add_stages_the_file() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    fs::write(dir.path().join("new"), "one\ntwo\n").unwrap();
    mark_intent_to_add(&repo, "new");
    let only = unstaged_hunk(&repo, "new", 0);

    stage_hunk(&repo, "new", &only).unwrap();

    assert_eq!(staged_text(&repo, "new"), "one\ntwo\n");
}

macro_rules! quoted_name_cases {
        ($($name:ident: $path:literal,)*) => {$(
            #[test]
            fn $name() {
                let (dir, repo) = fixture();
                commit_files(&repo, &[($path, Some("one\n"))]);
                fs::write(dir.path().join($path), "one\ntwo\n").unwrap();
                let only = unstaged_hunk(&repo, $path, 0);

                stage_hunk(&repo, $path, &only).unwrap();

                assert_eq!(staged_text(&repo, $path), "one\ntwo\n");
            }
        )*};
    }

quoted_name_cases! {
    staging_the_hunk_of_a_file_whose_name_holds_a_backslash_and_a_space_stages_it:
        "back\\slash name",
    staging_the_hunk_of_a_file_whose_name_holds_quotes_stages_it: "say \"hi\"",
    staging_the_hunk_of_a_file_whose_name_holds_every_control_byte_stages_it:
        "c\x01\x02\x03\x04\x05\x06\x07\x08\t\n\x0b\x0c\r\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f\x7f",
}

#[test]
fn staging_a_hunk_keeps_the_bytes_that_are_not_utf8() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))]);
    fs::write(dir.path().join("a"), b"one\n\xff\xfe\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_hunk(&repo, "a", &only).unwrap();

    assert_eq!(staged_bytes(&repo, "a"), b"one\n\xff\xfe\n");
}

#[test]
fn staging_a_hunk_of_an_executable_keeps_it_executable() {
    let (dir, repo) = fixture();
    write_executable(dir.path(), "run", "one\n");
    commit_files(&repo, &[("run", Some("one\n"))]);
    fs::write(dir.path().join("run"), "one\ntwo\n").unwrap();
    let only = unstaged_hunk(&repo, "run", 0);

    stage_hunk(&repo, "run", &only).unwrap();

    assert_eq!(staged_mode(&repo, "run"), EXECUTABLE);
}

#[test]
fn staging_the_hunk_of_an_untracked_executable_stages_it_executable() {
    let (dir, repo) = fixture();
    write_executable(dir.path(), "run", "one\n");
    let only = unstaged_hunk(&repo, "run", 0);

    stage_hunk(&repo, "run", &only).unwrap();

    assert_eq!(staged_mode(&repo, "run"), EXECUTABLE);
}

#[test]
fn staging_the_hunk_of_a_deleted_file_stages_its_deletion() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\n")), ("b", Some("1\n"))]);
    fs::remove_file(dir.path().join("a")).unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_hunk(&repo, "a", &only).unwrap();

    assert_eq!(index_paths(&repo), ["b"]);
}

#[test]
fn staging_a_hunk_that_rewrites_an_unterminated_last_line_stages_it() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo"))]);
    fs::write(dir.path().join("a"), "one\nTWO").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_hunk(&repo, "a", &only).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\nTWO");
}

#[test]
fn staging_an_added_line_of_a_run_keeps_the_old_line_left_unstaged_above_it() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("a\n"))]);
    fs::write(dir.path().join("a"), "A\nB\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_these_lines(&repo, "a", &only, &["+B\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "a\nB\n");
}

#[test]
fn staging_a_line_added_after_an_unterminated_last_line_terminates_that_line() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo"))]);
    fs::write(dir.path().join("a"), "one\ntwo\nthree\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_these_lines(&repo, "a", &only, &["+three\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\ntwo\nthree\n");
}

#[test]
fn staging_a_line_added_after_an_unterminated_last_line_and_that_line_terminated_stages_each_once()
{
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo"))]);
    fs::write(dir.path().join("a"), "one\ntwo\nthree\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_these_lines(&repo, "a", &only, &["+two\n", "+three\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\ntwo\nthree\n");
}

#[test]
fn staging_a_line_added_to_a_lone_unterminated_line_terminates_it() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("only"))]);
    fs::write(dir.path().join("a"), "only\nmore\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_these_lines(&repo, "a", &only, &["+more\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "only\nmore\n");
}

#[test]
fn staging_a_change_above_an_unterminated_last_line_leaves_that_line_unterminated() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("x\none\ntwo"))]);
    fs::write(dir.path().join("a"), "X\none\ntwo\nthree\n").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_these_lines(&repo, "a", &only, &["-x\n", "+X\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "X\none\ntwo");
}

#[test]
fn staging_the_hunk_of_a_file_emptied_stages_it_empty() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))]);
    fs::write(dir.path().join("a"), "").unwrap();
    let only = unstaged_hunk(&repo, "a", 0);

    stage_hunk(&repo, "a", &only).unwrap();

    assert_eq!(staged_text(&repo, "a"), "");
}

#[test]
fn staging_a_hunk_of_a_file_with_a_conflict_now_refuses_it_and_leaves_the_conflict() {
    let (other_dir, other) = fixture();
    commit_files(&other, &[("a", Some("base\n"))]);
    fs::write(other_dir.path().join("a"), "ours\n").unwrap();
    let shown = unstaged_hunk(&other, "a", 0);
    let (_dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

    let staged = stage_hunk(&repo, "a", &shown);

    assert_eq!(
        (staged, working_tree(&repo).unwrap().conflicted),
        (Err(Code::StaleHunk), vec![file("a", Change::Conflicted)])
    );
}

#[test]
fn a_regular_file_replaced_by_a_link_with_the_same_text_is_stale() {
    let (dir, repo) = fixture();
    let item = dir.path().join("item");
    fs::write(&item, "target").unwrap();
    let shown = unstaged_hunk(&repo, "item", 0);
    fs::remove_file(&item).unwrap();
    symlink("target", &item).unwrap();

    let refused = stage_hunk(&repo, "item", &shown);

    assert_eq!(refused, Err(Code::StaleHunk));
    assert_eq!(index_paths(&repo), Vec::<String>::new());
}
