use std::fs::File;
use std::io;
use std::process::Output;
use std::time::Duration;

use tokio::time::timeout;
use trunk_git::users_git::read_from_start;

use crate::remote_ops::RemoteProcess;

const TIME_TO_STOP: Duration = Duration::from_secs(5);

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

    pub(crate) async fn wait_bounded(self, budget: Duration) -> io::Result<Output> {
        let process = self.id().map(|pid| RemoteProcess { pid });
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

        Ok(Output {
            status,
            stdout: read_from_start(&mut self.stdout)?,
            stderr: read_from_start(&mut self.stderr)?,
        })
    }
}

#[cfg(all(test, unix))]
mod tests;
