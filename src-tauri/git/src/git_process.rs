use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::process::{Command, ExitStatus, Output, Stdio};

use git2::Repository;

use crate::child;
use crate::error::{Code, TrunkError};

/// Makes the git the user's terminal runs, started where it finds the repository.
///
/// Each app makes its own, since a window opened from the Finder has to ask the login
/// shell for the PATH that a terminal already has.
pub(crate) type UsersGit = fn(&Repository) -> Command;

#[must_use]
pub fn on_path(repo: &Repository) -> Command {
    let mut git = command();
    start_in(&mut git, repo);

    git
}

/// Git speaking English, since a refusal is told apart by its words, and taking the
/// messages it is handed as the UTF-8 they are.
#[must_use]
pub fn command() -> Command {
    let mut git = child::command("git");
    git.args(["-c", "i18n.commitEncoding=UTF-8"])
        .env("LANGUAGE", "en");

    git
}

/// Has `git` start where its paths are those of `repo`'s working tree, or in the
/// repository itself when it has none.
///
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

/// Runs `git` with `input` and returns what it printed, once it exits.
///
/// [`Command::output`] reads git's output to its end instead, and a process a hook
/// leaves running in the background holds that output open, so it would wait for that
/// process too.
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

/// Runs `git` with nothing to read and returns what it printed, once it exits.
///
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

/// Why git refused, in its own words where it gave any.
///
/// That is its stderr, else its stdout, where `git commit` says there is
/// nothing to commit, else its exit status, since a hook can refuse without
/// printing a word.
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
