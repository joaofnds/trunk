use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use trunk_git::error::{Code, TrunkError};
use trunk_git::users_git;

mod config;
mod running;

pub(crate) use config::UserConfig;
pub(crate) use running::RunningGit;
pub use trunk_git::users_git::refusal;

/// The git [`UserGit::in_repository`] starts, for the shared crate to run.
#[must_use]
pub fn command(repo: &git2::Repository) -> Command {
    UserGit::in_repository(repo).0
}

/// The git the user's terminal runs.
pub(crate) struct UserGit(Command);

impl UserGit {
    /// Git started in `dir`. The first one waits for the user's login shell to answer
    /// with its PATH, so async code builds it off the runtime.
    #[must_use]
    pub(crate) fn in_dir(dir: impl AsRef<Path>) -> Self {
        let mut git = Self::on_login_path();
        git.0.current_dir(dir);

        git
    }

    /// Git started for `repo`, as [`users_git::start_in`] does.
    #[must_use]
    pub(crate) fn in_repository(repo: &git2::Repository) -> Self {
        let mut git = Self::on_login_path();
        users_git::start_in(&mut git.0, repo);

        git
    }

    fn on_login_path() -> Self {
        let mut git = trunk_git::child::command("git");
        git.env("PATH", crate::shell_env::system_path())
            .env("LANGUAGE", "en");

        Self(git)
    }

    pub(crate) fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Self {
        self.0.arg(arg);
        self
    }

    pub(crate) fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.0.args(args);
        self
    }

    pub(crate) fn env(&mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> &mut Self {
        self.0.env(key, value);
        self
    }

    /// Runs git for a caller that needs only whether it succeeded.
    ///
    /// # Errors
    ///
    /// Returns `code` with the reason git would not start, or with [`refusal`]
    /// when git ran and failed.
    pub(crate) fn run(&mut self, code: Code) -> Result<(), TrunkError> {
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
    pub(crate) fn output(&mut self) -> io::Result<Output> {
        users_git::output(&mut self.0, Stdio::null())
    }

    pub(crate) fn stdin(&mut self, input: Stdio) -> &mut Self {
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
    pub(crate) fn spawn(self) -> io::Result<RunningGit> {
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

#[cfg(all(test, unix))]
mod tests;
