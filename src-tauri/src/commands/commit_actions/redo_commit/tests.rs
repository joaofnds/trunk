use trunk_git::error::Code;

use super::*;
use crate::repo_path::RepoPath;

#[test]
fn a_redo_runs_in_the_repository_its_undo_ran_in() {
    let here = RepoPath::from("/work/here");

    assert!(UndoneIn(&here).allow_redo_in(&here).is_ok());
}

#[test]
fn a_redo_is_refused_in_another_clone_of_the_repository() {
    let error = UndoneIn(&"/work/here".into())
        .allow_redo_in(&"/work/clone".into())
        .unwrap_err();

    assert_eq!(error.code, Code::RedoStale);
}
