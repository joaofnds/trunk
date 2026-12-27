mod lists;

use trunk_git::test_repo::stage_move;

use crate::diff::fixtures::edits::{uncommitted_crlf_edit, uncommitted_edit};
use lists::{hidden_when_staged, hidden_when_unstaged};

const LINES: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
const SPACED: &str = "1\n  2\n3\n4\n5\n6\n7\n8\n9\n";
const SPACED_AND_REWRITTEN: &str = "1\n  2\n3\n4\nfive\n6\n7\n8\n9\n";
const REWRITTEN: &str = "1\n2\n3\n4\nfive\n6\n7\n8\n9\n";

#[test]
fn an_unstaged_file_says_how_many_changes_its_diff_hides() {
    let ctx = uncommitted_edit("a.txt", LINES, SPACED_AND_REWRITTEN);

    assert_eq!(hidden_when_unstaged(&ctx), [("a.txt".to_owned(), Some(1))]);
}

#[test]
fn a_staged_file_says_how_many_changes_its_diff_hides() {
    let ctx = uncommitted_edit("a.txt", LINES, SPACED_AND_REWRITTEN);
    ctx.stage_file("a.txt").unwrap();

    assert_eq!(hidden_when_staged(&ctx), [("a.txt".to_owned(), Some(1))]);
}

#[test]
fn a_file_changed_by_whitespace_alone_says_so() {
    let ctx = uncommitted_edit("a.txt", LINES, SPACED);

    assert_eq!(hidden_when_unstaged(&ctx), [("a.txt".to_owned(), Some(1))]);
}

#[test]
fn a_file_git_checks_out_with_crlf_says_so() {
    let ctx = uncommitted_crlf_edit("a.txt", LINES, SPACED);

    assert_eq!(hidden_when_unstaged(&ctx), [("a.txt".to_owned(), Some(1))]);
}

#[test]
fn a_file_says_nothing_where_its_diff_hides_nothing() {
    let ctx = uncommitted_edit("a.txt", LINES, REWRITTEN);

    assert_eq!(hidden_when_unstaged(&ctx), [("a.txt".to_owned(), None)]);
}

#[test]
fn a_new_file_says_nothing() {
    let ctx = uncommitted_edit("a.txt", LINES, LINES);
    ctx.write("new.txt", SPACED);

    assert_eq!(hidden_when_unstaged(&ctx), [("new.txt".to_owned(), None)]);
}

#[test]
fn a_renamed_file_says_it_under_its_new_name() {
    let ctx = uncommitted_edit("a.txt", LINES, LINES);
    stage_move(&ctx.repo(), "a.txt", "b.txt");
    ctx.write("b.txt", SPACED);
    ctx.stage_file("b.txt").unwrap();

    assert_eq!(hidden_when_staged(&ctx), [("b.txt".to_owned(), Some(1))]);
}

#[test]
fn a_file_in_both_lists_counts_each_lists_own_changes() {
    let ctx = uncommitted_edit("a.txt", LINES, SPACED);
    ctx.stage_file("a.txt").unwrap();
    ctx.write("a.txt", "1\n  2\n3\n  4\n5\n  6\n7\n8\n9\n");

    assert_eq!(hidden_when_staged(&ctx), [("a.txt".to_owned(), Some(1))]);
    assert_eq!(hidden_when_unstaged(&ctx), [("a.txt".to_owned(), Some(2))]);
}
