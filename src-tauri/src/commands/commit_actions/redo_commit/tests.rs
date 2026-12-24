use trunk_git::error::Code;

use super::*;

#[test]
fn a_redo_runs_in_the_repository_its_undo_ran_in() {
    assert!(UndoneIn("/work/here").allow_redo_in("/work/here").is_ok());
}

#[test]
fn a_redo_is_refused_in_another_clone_of_the_repository() {
    let error = UndoneIn("/work/here")
        .allow_redo_in("/work/clone")
        .unwrap_err();

    assert_eq!(error.code, Code::RedoStale);
}
