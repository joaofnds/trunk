use trunk_git::test_repo::{add_to_config, fixture};

use super::*;

#[test]
fn a_remote_marked_as_a_promisor_with_no_value_makes_a_partial_clone() {
    let (dir, repo) = fixture();
    add_to_config(&repo, "[remote \"origin\"]\n\tpromisor\n");

    let history_git = tauri::async_runtime::block_on(HistoryGit::reading(
        dir.path(),
        &HistoryStart::new(git2::Oid::ZERO_SHA1, "a.txt"),
    ))
    .unwrap();

    assert!(history_git.partial_clone);
}

#[cfg(unix)]
#[test]
fn a_git_without_the_flag_that_stops_fetching_is_named() {
    let history_git = HistoryGit {
        dir: PathBuf::from("/nonexistent"),
        partial_clone: true,
        start: HistoryStart::new(git2::Oid::ZERO_SHA1, "retry.ts"),
    };
    let output = std::process::Output {
        status: std::os::unix::process::ExitStatusExt::from_raw(129 << 8),
        stdout: Vec::new(),
        stderr: b"unknown option: --no-lazy-fetch\n".to_vec(),
    };

    assert_eq!(
        tauri::async_runtime::block_on(history_git.refusal_of(&output, Code::BlameError)).code,
        Code::NeedsNewerGit
    );
}

#[cfg(unix)]
#[test]
fn any_other_refusal_keeps_the_callers_code() {
    let history_git = HistoryGit {
        dir: PathBuf::from("/nonexistent"),
        partial_clone: true,
        start: HistoryStart::new(git2::Oid::ZERO_SHA1, "retry.ts"),
    };
    let output = std::process::Output {
        status: std::os::unix::process::ExitStatusExt::from_raw(128 << 8),
        stdout: Vec::new(),
        stderr: b"fatal: bad revision\n".to_vec(),
    };

    let error =
        tauri::async_runtime::block_on(history_git.refusal_of(&output, Code::FileHistoryError));

    assert_eq!(error.code, Code::FileHistoryError);
    assert!(error.message.contains("bad revision"), "{}", error.message);
}
