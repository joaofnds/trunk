use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::channel;

use trunk_git::test_repo::DEADLINE;

use crate::common::context::TestContext;
use crate::common::process::end;

/// What the child wrote once it exits. One that hangs is killed, since a review verb
/// that opened the window instead of answering would never exit.
pub(crate) fn wait_or_kill(child: Child) -> Output {
    let pid = child.id();
    let (exited, output) = channel();
    std::thread::spawn(move || exited.send(child.wait_with_output()));

    let Ok(output) = output.recv_timeout(DEADLINE) else {
        end(pid, libc::SIGKILL);
        panic!("trunk did not exit in a minute: it hangs, or it opened the window instead");
    };

    output.expect("wait_with_output failed")
}

/// What it printed, once it has done what it was asked.
pub(crate) fn printed(answer: Output) -> String {
    assert!(
        answer.status.success(),
        "{}",
        String::from_utf8_lossy(&answer.stderr)
    );

    String::from_utf8(answer.stdout).unwrap()
}

pub(crate) fn trunk_review(args: &[&str], data_dir: &Path) -> Output {
    trunk_review_in(data_dir, args, data_dir)
}

pub(crate) fn review_cli(ctx: &TestContext, args: &[&str]) -> Output {
    trunk_review_in(ctx.repo_path(), args, ctx.data_dir())
}

pub(crate) fn spawn_review(ctx: &TestContext, args: &[&str], stdin: Stdio) -> Child {
    command(ctx.repo_path(), &under_review(args), ctx.data_dir())
        .stdin(stdin)
        .spawn()
        .expect("failed to spawn the trunk binary")
}

pub(crate) fn trunk_review_in(cwd: &Path, args: &[&str], data_dir: &Path) -> Output {
    trunk(cwd, &under_review(args), data_dir)
}

fn under_review<'args>(args: &[&'args str]) -> Vec<&'args str> {
    [&["review"], args].concat()
}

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
    let child = command(cwd, args, data_dir)
        .envs(env.iter().copied())
        .spawn()
        .expect("failed to spawn the trunk binary");

    wait_or_kill(child)
}

fn command(cwd: &Path, args: &[&str], data_dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_trunk"));
    command
        .args(args)
        .current_dir(cwd)
        .env("TRUNK_DATA_DIR", data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    command
}
