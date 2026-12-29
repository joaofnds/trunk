mod scripts;

use trunk_lib::file_diff::FileMode::{Executable, Plain};

use crate::diff::fixtures::commits::head_oid;
use scripts::{made_executable, one_script};

#[test]
fn a_commit_that_made_a_file_executable_says_so() {
    let context = made_executable();

    let diff = context
        .diff_commit_file(&head_oid(&context), "run.sh")
        .unwrap();

    assert_eq!(
        (diff.old_mode, diff.new_mode),
        (Some(Plain), Some(Executable))
    );
    assert_eq!(diff.hunks, []);
}

#[test]
fn a_file_made_executable_in_the_working_tree_says_so() {
    let context = one_script();
    context.make_executable("run.sh");

    let diff = context.diff_unstaged("run.sh").unwrap();

    assert_eq!(
        (diff.old_mode, diff.new_mode),
        (Some(Plain), Some(Executable))
    );
}

#[test]
fn a_file_that_stops_being_executable_says_so() {
    let context = made_executable();
    context.make_plain("run.sh");

    let diff = context.diff_unstaged("run.sh").unwrap();

    assert_eq!(
        (diff.old_mode, diff.new_mode),
        (Some(Executable), Some(Plain))
    );
}

#[test]
fn an_edit_that_comes_with_a_new_mode_says_so_beside_its_lines() {
    let context = one_script();
    context.write("run.sh", "echo bye\n");
    context.make_executable("run.sh");

    let diff = context.diff_unstaged("run.sh").unwrap();

    assert_eq!(
        (diff.old_mode, diff.new_mode),
        (Some(Plain), Some(Executable))
    );
    assert_eq!(diff.hunks.len(), 1);
}

#[test]
fn an_edit_that_keeps_the_mode_has_the_same_one_on_both_sides() {
    let context = made_executable();
    context.write("run.sh", "echo bye\n");

    let diff = context.diff_unstaged("run.sh").unwrap();

    assert_eq!(
        (diff.old_mode, diff.new_mode),
        (Some(Executable), Some(Executable))
    );
}

#[test]
fn a_new_executable_file_has_no_mode_before() {
    let context = one_script();
    context.write("new.sh", "echo new\n");
    context.make_executable("new.sh");

    let diff = context.diff_unstaged("new.sh").unwrap();

    assert_eq!((diff.old_mode, diff.new_mode), (None, Some(Executable)));
}
