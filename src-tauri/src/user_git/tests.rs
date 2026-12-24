use super::*;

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
fn git_finds_a_repository_kept_inside_its_own_working_tree() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let repo = git2::Repository::init_bare(home.join("share/repo.git")).unwrap();
    let mut config = repo.config().unwrap();
    config.set_bool("core.bare", false).unwrap();
    config
        .set_str("core.worktree", home.to_str().unwrap())
        .unwrap();
    let repo = git2::Repository::open(repo.path()).unwrap();

    let output = UserGit::in_repository(&repo)
        .args(["rev-parse", "--show-prefix"])
        .output()
        .unwrap();

    assert_eq!(top_level(&repo), home.to_str().unwrap());
    assert_eq!(output.stdout, b"\n");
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
