use std::ffi::OsStr;
use std::fmt::Debug;
use std::path::Path;

use crate::child;
use crate::git_process::refusal;

/// Runs git in `dir` as a terminal there does, and answers what it printed.
///
/// # Panics
///
/// When git will not run or refuses.
#[track_caller]
pub fn git<S: AsRef<OsStr> + Debug>(dir: impl AsRef<Path>, args: &[S]) -> String {
    let output = child::command("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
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
