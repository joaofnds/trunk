use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::process::{Command, ExitStatus, Output, Stdio};
use trunk_git::error::{Code, TrunkError};

mod config;
mod running;

pub use config::UserConfig;
pub use running::RunningGit;

/// The git the user's terminal runs.
///
/// [`UserGit::output`] returns when git exits. [`Command::output`] reads git's
/// output to its end instead, and a process a hook leaves running in the
/// background holds that output open, so it would wait for that process too.
pub struct UserGit(Command);

impl UserGit {
    /// Git started in `dir`. The first one waits for the user's login shell to answer
    /// with its PATH, so async code builds it off the runtime.
    #[must_use]
    pub fn in_dir(dir: impl AsRef<Path>) -> Self {
        let mut git = trunk_git::child::command("git");
        git.current_dir(dir)
            .env("PATH", crate::shell_env::system_path())
            .env("LANGUAGE", "en");

        Self(git)
    }

    /// Runs where git finds `repo` on its own, which its working tree is not when
    /// `core.worktree` puts that elsewhere, and a bare repository has none.
    #[must_use]
    pub fn in_repository(repo: &git2::Repository) -> Self {
        let checkout = repo
            .workdir()
            .filter(|workdir| workdir.join(".git").exists());

        Self::in_dir(checkout.unwrap_or_else(|| repo.path()))
    }

    pub fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Self {
        self.0.arg(arg);
        self
    }

    pub fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.0.args(args);
        self
    }

    pub fn env(&mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> &mut Self {
        self.0.env(key, value);
        self
    }

    /// Runs git for a caller that needs only whether it succeeded.
    ///
    /// # Errors
    ///
    /// Returns `code` with the reason git would not start, or with [`refusal`]
    /// when git ran and failed.
    pub fn run(&mut self, code: Code) -> Result<(), TrunkError> {
        let output = self
            .output()
            .map_err(|e| TrunkError::new(code, e.to_string()))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(TrunkError::new(code, refusal(&output)))
        }
    }

    /// Runs git with no input and returns what it printed, once it exits.
    ///
    /// # Errors
    ///
    /// Returns the error from starting git or from the files that hold its output.
    pub fn output(&mut self) -> io::Result<Output> {
        let mut stdout = tempfile::tempfile()?;
        let mut stderr = tempfile::tempfile()?;

        let status = self
            .0
            .stdin(Stdio::null())
            .stdout(stdout.try_clone()?)
            .stderr(stderr.try_clone()?)
            .status()?;

        Ok(Output {
            status,
            stdout: read_from_start(&mut stdout)?,
            stderr: read_from_start(&mut stderr)?,
        })
    }

    pub fn stdin(&mut self, input: Stdio) -> &mut Self {
        self.0.stdin(input);
        self
    }

    /// Starts git in a process group of its own, for a command the user can cancel
    /// while it runs.
    ///
    /// Its stdout and stderr go to files, so waiting for it ends at git's exit and
    /// a large diffstat cannot stall it.
    ///
    /// # Errors
    ///
    /// Returns the error from making the files for git's output or from starting git.
    pub fn spawn(self) -> io::Result<RunningGit> {
        let stdout = tempfile::tempfile()?;
        let stderr = tempfile::tempfile()?;
        let mut git = tokio::process::Command::from(self.0);
        #[cfg(unix)]
        trunk_git::child::lead_own_session(git.as_std_mut());
        git.stdout(stdout.try_clone()?)
            .stderr(stderr.try_clone()?)
            .kill_on_drop(true);

        Ok(RunningGit {
            child: git.spawn()?,
            stdout,
            stderr,
        })
    }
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

fn read_from_start(file: &mut File) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.read_to_end(&mut bytes)?;

    Ok(bytes)
}

#[cfg(all(test, unix))]
mod tests;
