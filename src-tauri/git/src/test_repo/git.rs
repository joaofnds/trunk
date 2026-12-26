use std::ffi::OsStr;
use std::fmt::Debug;
use std::path::Path;
use std::process::Output;

use crate::child;
use crate::git_process::refusal;

/// Runs git in `dir` as a terminal there does, and answers what it printed.
///
/// # Panics
///
/// When git will not run or refuses.
#[track_caller]
pub fn git<S: AsRef<OsStr> + Debug>(dir: impl AsRef<Path>, args: &[S]) -> String {
    let output = run(dir, args);
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        refusal(&output)
    );

    String::from_utf8(output.stdout)
        .unwrap()
        .trim_end()
        .to_owned()
}

/// Runs git in `dir` where it has to stop before it is done, as on a conflict.
#[cfg(test)]
#[track_caller]
pub(crate) fn git_that_stops<S: AsRef<OsStr> + Debug>(dir: impl AsRef<Path>, args: &[S]) {
    let output = run(dir, args);

    assert!(!output.status.success(), "git {args:?} did not stop");
}

fn run<S: AsRef<OsStr>>(dir: impl AsRef<Path>, args: &[S]) -> Output {
    child::command("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}
