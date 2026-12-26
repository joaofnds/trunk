use std::process::Command;

use git2::Repository;

use crate::git_process::on_path;

const REFUSES_TO_ABORT: &str = r#"
case "$*" in
    *--abort) echo "abort refused" >&2; exit 1 ;;
    *) exec git "$@" ;;
esac
"#;

pub(super) fn git_that_will_not_abort(repo: &Repository) -> Command {
    let git = on_path(repo);
    let mut shell = Command::new("/bin/sh");
    shell
        .current_dir(repo.workdir().unwrap())
        .args(["-c", REFUSES_TO_ABORT, "git"])
        .args(git.get_args());

    shell
}
