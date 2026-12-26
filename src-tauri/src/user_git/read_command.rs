use std::io::ErrorKind;
use std::process::Output;
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};

use super::UserGit;

#[derive(Clone, Copy)]
pub(crate) struct ReadCommand {
    pub name: &'static str,
    pub failed: Code,
    pub timed_out: Code,
}

const DEADLINE: Duration = Duration::from_secs(10);

impl ReadCommand {
    /// Runs `git` to its end, whether or not it succeeds.
    pub(crate) async fn run(self, git: UserGit) -> Result<Output, TrunkError> {
        let failed = |error: std::io::Error| TrunkError::new(self.failed, error.to_string());

        git.spawn()
            .map_err(failed)?
            .wait_bounded(DEADLINE)
            .await
            .map_err(|error| match error.kind() {
                ErrorKind::TimedOut => TrunkError::new(
                    self.timed_out,
                    format!(
                        "{} ran past {} seconds and was stopped.",
                        self.name,
                        DEADLINE.as_secs()
                    ),
                ),
                _ => failed(error),
            })
    }
}
