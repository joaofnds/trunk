use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

use crate::common::context::TestContext;
use crate::common::process::end;

/// What the child wrote once it exits. A hang here means the argv branch fell
/// through to the GUI, which would block forever, so past `deadline` it is killed.
pub(crate) fn wait_or_kill(child: Child, deadline: Duration) -> Output {
    let pid = child.id();
    let (exited, output) = channel();
    std::thread::spawn(move || exited.send(child.wait_with_output()));

    let Ok(output) = output.recv_timeout(deadline) else {
        end(pid, libc::SIGKILL);
        panic!("the process did not exit — the review branch fell through to the GUI");
    };
    output.expect("wait_with_output failed")
}

pub(crate) fn trunk_review(args: &[&str], data_dir: &Path) -> Output {
    trunk_review_in(data_dir, args, data_dir)
}

/// Run `trunk review …` inside the context's repository.
pub(crate) fn review_cli(ctx: &TestContext, args: &[&str]) -> Output {
    trunk_review_in(ctx.repo_path(), args, ctx.data_dir())
}

/// Run `trunk review …` with `cwd` as the working directory — repo discovery
/// starts there when `--repo` is absent.
pub(crate) fn trunk_review_in(cwd: &Path, args: &[&str], data_dir: &Path) -> Output {
    let mut full = vec!["review"];
    full.extend_from_slice(args);
    trunk(cwd, &full, data_dir)
}

/// Run `trunk …` with the given argv (no `review` prepended), `cwd` as the
/// working directory and `data_dir` as the store location.
pub(crate) fn trunk(cwd: &Path, args: &[&str], data_dir: &Path) -> Output {
    trunk_with_env(cwd, args, data_dir, &[])
}

/// `trunk`, with `env` added to the child's environment and never to this
/// process's, since env mutation races parallel tests here.
pub(crate) fn trunk_with_env(
    cwd: &Path,
    args: &[&str],
    data_dir: &Path,
    env: &[(&str, &Path)],
) -> Output {
    let child = Command::new(env!("CARGO_BIN_EXE_trunk"))
        .args(args)
        .current_dir(cwd)
        .env("TRUNK_DATA_DIR", data_dir)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn the trunk binary");
    wait_or_kill(child, Duration::from_secs(10))
}
