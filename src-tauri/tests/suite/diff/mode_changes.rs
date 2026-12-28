mod scripts;

use crate::diff::fixtures::commits::head_oid;
use scripts::{made_executable, one_script};

#[test]
fn a_commit_that_made_a_file_executable_says_so() {
    let ctx = made_executable();

    let diff = ctx.diff_commit_file(&head_oid(&ctx), "run.sh").unwrap();

    assert_eq!(diff.executable, Some(true));
    assert_eq!(diff.hunks, []);
}

#[test]
fn a_file_made_executable_in_the_working_tree_says_so() {
    let ctx = one_script();
    ctx.make_executable("run.sh");

    let diff = ctx.diff_unstaged("run.sh").unwrap();

    assert_eq!(diff.executable, Some(true));
}

#[test]
fn a_file_that_stops_being_executable_says_so() {
    let ctx = made_executable();
    ctx.make_plain("run.sh");

    let diff = ctx.diff_unstaged("run.sh").unwrap();

    assert_eq!(diff.executable, Some(false));
}

#[test]
fn an_edit_that_comes_with_a_new_mode_says_so_beside_its_lines() {
    let ctx = one_script();
    ctx.write("run.sh", "echo bye\n");
    ctx.make_executable("run.sh");

    let diff = ctx.diff_unstaged("run.sh").unwrap();

    assert_eq!(diff.executable, Some(true));
    assert_eq!(diff.hunks.len(), 1);
}

#[test]
fn an_edit_that_keeps_the_mode_says_nothing_of_it() {
    let ctx = made_executable();
    ctx.write("run.sh", "echo bye\n");

    let diff = ctx.diff_unstaged("run.sh").unwrap();

    assert_eq!(diff.executable, None);
}

#[test]
fn a_new_executable_file_has_no_mode_before() {
    let ctx = one_script();
    ctx.write("new.sh", "echo new\n");
    ctx.make_executable("new.sh");

    let diff = ctx.diff_unstaged("new.sh").unwrap();

    assert_eq!(diff.executable, None);
}
