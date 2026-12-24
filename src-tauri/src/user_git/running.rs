use std::fs::File;
use std::io;
use std::process::Output;
use std::time::Duration;

use trunk_git::users_git::read_from_start;

/// A git started by [`UserGit::spawn`](super::UserGit::spawn).
pub(crate) struct RunningGit {
    pub(super) child: tokio::process::Child,
    pub(super) stdout: File,
    pub(super) stderr: File,
}

impl RunningGit {
    /// Git's process id, which is also its process group's.
    #[must_use]
    pub(crate) fn id(&self) -> Option<u32> {
        self.child.id()
    }

    /// # Errors
    ///
    /// Stops and joins Git and its filter process group when the deadline expires.
    pub(crate) async fn wait_bounded(self, budget: Duration) -> io::Result<Output> {
        let pid = self.id();
        let mut wait = std::pin::pin!(self.wait());
        if let Ok(result) = tokio::time::timeout(budget, &mut wait).await {
            return result;
        }

        if let Some(pid) = pid {
            crate::remote_ops::RemoteProcess::background(pid).stop();
        }
        wait.await?;
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "git ran past its deadline and was stopped",
        ))
    }

    /// Waits for git to exit and returns its status and what it printed.
    ///
    /// # Errors
    ///
    /// Returns the error from waiting for git, which kills it, or from reading its
    /// output.
    pub(crate) async fn wait(mut self) -> io::Result<Output> {
        let status = match self.child.wait().await {
            Ok(status) => status,
            Err(error) => {
                let _ = self.child.kill().await;
                return Err(error);
            }
        };

        Ok(Output {
            status,
            stdout: read_from_start(&mut self.stdout)?,
            stderr: read_from_start(&mut self.stderr)?,
        })
    }
}

#[cfg(all(test, unix))]
mod tests;
