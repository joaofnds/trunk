use trunk_git::error::Code;
use trunk_lib::remote::PullStrategy;

use crate::remote::fixtures::divergence::diverged_on_file_txt;
use crate::remote::fixtures::repo::read;
use crate::remote::fixtures::safety_copy::{
    blob_at, pull_safety_copy_tree, stash_names, the_kept_copy,
};
use crate::remote::fixtures::script_barrier::ScriptBarrier;

#[cfg(unix)]
#[test]
fn pull_cancelled_during_its_fetch_leaves_the_stash_list_and_the_tree_as_they_were() {
    let context = diverged_on_file_txt("true");
    context.write("notes.txt", "uncommitted notes");
    let barrier = ScriptBarrier::new();
    barrier.hold_the_fetch(&context);

    let error = context
        .remote()
        .pull_cancelled_once(Some(PullStrategy::Rebase), barrier.wait_started())
        .unwrap_err();

    assert_eq!(error.code, Code::Cancelled);
    assert_eq!(error.pull_safety_copy, None);
    assert_eq!(stash_names(&context), Vec::<String>::new());
    assert_eq!(read(&context, "notes.txt"), "uncommitted notes");
}

#[cfg(unix)]
#[test]
fn pull_cancelled_after_git_took_its_autostash_keeps_the_copy() {
    let context = diverged_on_file_txt("true");
    context.write("notes.txt", "uncommitted notes");
    let barrier = ScriptBarrier::new();
    barrier.write_script(&context.repo_path().join(".git/hooks/pre-rebase"), "");

    let error = context
        .remote()
        .pull_cancelled_once(Some(PullStrategy::Rebase), barrier.wait_started())
        .unwrap_err();

    assert_eq!(error.code, Code::Cancelled);
    assert_eq!(error.pull_safety_copy, Some(the_kept_copy()));
    let rebase_dir: Vec<_> = std::fs::read_dir(context.repo_path().join(".git/rebase-merge"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(rebase_dir, ["autostash"]);
    let copy = pull_safety_copy_tree(&context).expect("the cancelled pull keeps the copy");
    assert_eq!(blob_at(&context, copy, "notes.txt"), "uncommitted notes");
}

#[cfg(unix)]
#[test]
fn aborting_what_a_cancelled_pull_left_puts_the_uncommitted_change_back() {
    let context = diverged_on_file_txt("true");
    context.write("notes.txt", "uncommitted notes");
    let barrier = ScriptBarrier::new();
    barrier.write_script(&context.repo_path().join(".git/hooks/pre-rebase"), "");
    context
        .remote()
        .pull_cancelled_once(Some(PullStrategy::Rebase), barrier.wait_started())
        .unwrap_err();

    context.rebase_abort().unwrap();

    assert_eq!(context.operation_under_way(), None);
    assert_eq!(read(&context, "notes.txt"), "uncommitted notes");
}
