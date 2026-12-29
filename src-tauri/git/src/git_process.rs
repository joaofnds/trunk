use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::process::{Command, ExitStatus, Output, Stdio};

use git2::Repository;

use crate::child;
use crate::error::{Code, TrunkError};

/// A window opened from the Finder has to ask the login shell for the PATH that a
/// terminal already has, so each app makes its own.
pub(crate) type UsersGit = fn(&Repository) -> Command;

#[must_use]
pub fn on_path(repo: &Repository) -> Command {
    let mut git = command();
    start_in(&mut git, repo);

    git
}

/// A refusal is told apart by its words, so git speaks English here.
#[must_use]
pub fn command() -> Command {
    let mut git = child::command("git");
    git.args(["-c", "i18n.commitEncoding=UTF-8"])
        .env("LANGUAGE", "en");

    git
}

/// A working tree with no `.git` in it does not lead git to its repository, so git is
/// told where that is.
pub fn start_in(git: &mut Command, repo: &Repository) {
    let Some(workdir) = repo.workdir() else {
        git.current_dir(repo.path());
        return;
    };

    git.current_dir(workdir);
    if !workdir.join(".git").exists() {
        git.env("GIT_DIR", repo.path())
            .env("GIT_WORK_TREE", workdir);
    }
}

/// [`Command::output`] reads git's output to its end, and a process a hook leaves running
/// in the background holds that output open, so it would wait for that process too.
///
/// # Errors
///
/// Returns the error from starting git or from the files that hold its output.
pub fn output(git: &mut Command, input: Stdio) -> io::Result<Output> {
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;

    let status = git
        .stdin(input)
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .status()?;

    Ok(Output {
        status,
        stdout: read_from_start(&mut stdout)?,
        stderr: read_from_start(&mut stderr)?,
    })
}

/// # Errors
///
/// Returns `code` when it will not start.
pub(crate) fn output_or(git: &mut Command, code: Code) -> Result<Output, TrunkError> {
    output(git, Stdio::null()).map_err(|error| TrunkError::new(code, error.to_string()))
}

/// # Errors
///
/// Returns `code` when `git` will not start, and carrying git's own message when it
/// refuses.
pub(crate) fn run(git: &mut Command, code: Code) -> Result<(), TrunkError> {
    let output = output_or(git, code)?;
    if output.status.success() {
        return Ok(());
    }

    Err(TrunkError::new(code, refusal(&output)))
}

/// `git commit` says on stdout that there is nothing to commit, and a hook can refuse
/// without printing a word.
#[must_use]
pub fn refusal(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    [stderr.trim(), stdout.trim()]
        .into_iter()
        .find(|text| !text.is_empty())
        .map_or_else(|| silent_refusal(output.status), str::to_owned)
}

fn silent_refusal(status: ExitStatus) -> String {
    status.code().map_or_else(
        || "git was stopped by a signal and printed no reason.".to_owned(),
        |code| {
            format!(
                "git exited with code {code} and printed no reason. A hook may have refused it."
            )
        },
    )
}

/// # Errors
///
/// When the file will not read.
pub fn read_from_start(file: &mut File) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.read_to_end(&mut bytes)?;

    Ok(bytes)
}

#[cfg(all(test, unix))]
mod tests;
