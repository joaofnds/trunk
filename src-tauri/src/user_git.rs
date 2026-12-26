use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use trunk_git::error::{Code, TrunkError};
use trunk_git::users_git;

mod config;
mod git_error;
mod read_command;
mod reserved_git;
mod running;

pub(crate) use config::UserConfig;
pub use git_error::classify_git_error;
pub(crate) use read_command::ReadCommand;
pub(crate) use reserved_git::ReservedGit;
pub(crate) use running::RunningGit;
pub use trunk_git::users_git::refusal;

#[must_use]
pub fn command(repo: &git2::Repository) -> Command {
    UserGit::in_repository(repo).0
}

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

    #[must_use]
    pub(crate) fn in_repository(repo: &git2::Repository) -> Self {
        let mut git = Self::on_login_path();
        users_git::start_in(&mut git.0, repo);

        git
    }

    fn on_login_path() -> Self {
        let mut git = trunk_git::child::command("git");
        // Git takes the messages Trunk hands it to be in this encoding, and they are UTF-8.
        git.args(["-c", "i18n.commitEncoding=UTF-8"])
            .env("PATH", crate::shell_env::system_path())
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

    pub(crate) fn output(&mut self) -> io::Result<Output> {
        users_git::output(&mut self.0, Stdio::null())
    }

    /// Starts git in a process group of its own, for a command the user can cancel
    /// while it runs.
    ///
    /// Its stdout and stderr go to files, so waiting for it ends at git's exit and
    /// a large diffstat cannot stall it.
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
