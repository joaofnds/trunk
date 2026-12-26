use trunk_git::git_process::refusal;

use crate::user_git::UserGit;

pub(super) fn top_level(repo: &git2::Repository) -> String {
    let output = UserGit::in_repository(repo)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", refusal(&output));

    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
