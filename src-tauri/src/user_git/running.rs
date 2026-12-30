use std::fs::File;
use std::io;
use std::process::Output;
use std::time::Duration;

use tokio::time::timeout;
use trunk_git::child::ProcessGroup;
use trunk_git::git_process::read_from_start;

use crate::off_the_runtime::off_the_runtime;

const TIME_TO_STOP: Duration = Duration::from_secs(5);

pub(crate) struct RunningGit {
    pub(super) child: tokio::process::Child,
    pub(super) stdout: File,
    pub(super) stderr: File,
}

impl RunningGit {
    /// Also the id of git's process group.
    #[must_use]
    pub(crate) fn id(&self) -> Option<u32> {
        self.child.id()
    }

    pub(crate) async fn wait_bounded(self, budget: Duration) -> io::Result<Output> {
        let process = self.id().map(|pid| ProcessGroup { pid });
        let mut wait = std::pin::pin!(self.wait());
        if let Ok(result) = timeout(budget, &mut wait).await {
            return result;
        }

        if let Some(process) = process {
            process.stop();
            if timeout(TIME_TO_STOP, &mut wait).await.is_err() {
                process.kill();
                wait.await?;
            }
            process.stop_late_children();
        }

        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "git ran past its deadline and was stopped",
        ))
    }

    pub(crate) async fn wait(mut self) -> io::Result<Output> {
        let status = match self.child.wait().await {
            Ok(status) => status,
            Err(error) => {
                let _ = self.child.kill().await;
                return Err(error);
            }
        };

        let (mut stdout, mut stderr) = (self.stdout, self.stderr);
        let printed = off_the_runtime(move || {
            Ok((read_from_start(&mut stdout), read_from_start(&mut stderr)))
        });
        let (stdout, stderr) = printed.await.map_err(io::Error::other)?;

        Ok(Output {
            status,
            stdout: stdout?,
            stderr: stderr?,
        })
    }
}

#[cfg(all(test, unix))]
mod tests;
