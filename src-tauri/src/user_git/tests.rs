use super::*;
use std::os::unix::process::ExitStatusExt;

const fn silent(status: ExitStatus) -> Output {
    Output {
        status,
        stdout: Vec::new(),
        stderr: Vec::new(),
    }
}

#[test]
fn a_silent_exit_names_its_code_and_the_hook_that_may_have_refused() {
    let refused = silent(ExitStatus::from_raw(1 << 8));

    assert_eq!(
        refusal(&refused),
        "git exited with code 1 and printed no reason. A hook may have refused it."
    );
}

#[test]
fn a_silent_kill_says_a_signal_stopped_git() {
    let killed = silent(ExitStatus::from_raw(9));

    assert_eq!(
        refusal(&killed),
        "git was stopped by a signal and printed no reason."
    );
}

#[test]
fn stderr_wins_over_stdout_and_is_trimmed() {
    let output = Output {
        status: ExitStatus::from_raw(1 << 8),
        stdout: b"nothing to commit\n".to_vec(),
        stderr: b"\n  error: refused\n".to_vec(),
    };

    assert_eq!(refusal(&output), "error: refused");
}

/// The working tree git reports for a git run in `repo`.
fn top_level(repo: &git2::Repository) -> String {
    let output = UserGit::in_repository(repo)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", refusal(&output));

    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn git_runs_in_the_working_tree_of_a_repository() {
    let (dir, repo) = trunk_git::test_repo::fixture();
    let workdir = dir.path().canonicalize().unwrap();

    assert_eq!(top_level(&repo), workdir.to_str().unwrap());
}

#[test]
fn git_finds_a_repository_whose_working_tree_is_elsewhere() {
    let (dir, repo) = trunk_git::test_repo::fixture();
    let elsewhere = tempfile::tempdir().unwrap();
    let elsewhere = elsewhere.path().canonicalize().unwrap();
    repo.config()
        .unwrap()
        .set_str("core.worktree", elsewhere.to_str().unwrap())
        .unwrap();
    let repo = git2::Repository::open(dir.path()).unwrap();

    assert_eq!(top_level(&repo), elsewhere.to_str().unwrap());
}

#[test]
fn git_runs_in_a_bare_repository_itself() {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init_bare(dir.path()).unwrap();

    let output = UserGit::in_repository(&repo)
        .args(["rev-parse", "--is-bare-repository"])
        .output()
        .unwrap();

    assert_eq!(output.stdout, b"true\n");
}

/// A translated git puts words of its own where Trunk looks for the refusal it can
/// recover from.
#[test]
fn git_is_asked_to_speak_english() {
    let (_dir, repo) = trunk_git::test_repo::fixture();

    let output = UserGit::in_repository(&repo)
        .args(["-c", "alias.language=!echo $LANGUAGE", "language"])
        .output()
        .unwrap();

    assert_eq!(String::from_utf8(output.stdout).unwrap(), "en\n");
}
