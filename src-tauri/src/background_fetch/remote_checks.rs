use std::path::PathBuf;
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};
use trunk_git::fetch::RemoteToCheck;
use trunk_git::remote_name::RemoteName;

use super::BackgroundFetch;
use super::freshness::{Check, Fetched};
use super::report::RemoteOutcome;
use crate::activity::Activity;
use crate::ref_state::RefState;
use crate::remote_ops::RemoteReservation;
use crate::state::{PublishedGraphs, RepoSession};
use crate::user_git::{ReservedGit, UserGit};

/// Leaves `FETCH_HEAD` naming what the user fetched last. Repacking is turned off by the
/// setting because git does not hand `--no-auto-maintenance` on to a submodule's fetch.
const FETCH: [&str; 4] = [
    "-c",
    "maintenance.auto=false",
    "fetch",
    "--no-write-fetch-head",
];

/// Without the second, `fetch.pruneTags` would have the first delete every tag only the
/// user has.
const PRUNE: [&str; 2] = ["--prune", "--no-prune-tags"];

/// Has git fail where it would ask the user to sign in, since they did not start this fetch.
/// An empty `GIT_ASKPASS` also turns off what `core.askPass` and `SSH_ASKPASS` name.
const ASKING_NOBODY: [(&str, &str); 4] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_ASKPASS", ""),
    ("SSH_ASKPASS_REQUIRE", "never"),
    ("GCM_INTERACTIVE", "never"),
];

pub(super) enum Halt {
    SessionClosed,
    Cancelled,
    RefsUnreadable { code: Code },
}

pub(super) struct RemoteChecks<'a> {
    pub(super) activity: &'a Activity,
    pub(super) service: &'a BackgroundFetch,
    pub(super) cache: &'a PublishedGraphs,
    pub(super) session: RepoSession<'a>,
    pub(super) reservation: &'a RemoteReservation<'a>,
    pub(super) location: PathBuf,
    pub(super) interval: Duration,
    pub(super) outcomes: Vec<RemoteOutcome>,
}

impl RemoteChecks<'_> {
    pub(super) async fn run(&mut self, remotes: &[RemoteToCheck]) -> Result<(), Halt> {
        for remote in remotes {
            self.check(remote).await?;
        }

        Ok(())
    }

    async fn check(&mut self, remote: &RemoteToCheck) -> Result<(), Halt> {
        let name = &remote.name;
        if let Some(deferred) = self.service.deferred(self.cache, self.session, name)? {
            self.outcomes.push(deferred);
            return Ok(());
        }

        let before = match self.refs().await {
            Ok(before) => before,
            Err(error) => {
                let code = error.code;
                self.record(name, Err(error))?;
                return Err(Halt::RefsUnreadable { code });
            }
        };

        let answered = self.fetch(remote).await;
        let changed = self.refs().await.is_ok_and(|after| after != before);
        let found = if changed {
            Fetched::Changed
        } else {
            Fetched::Unchanged
        };

        self.record(name, answered.map(|()| found))?;
        if self.reservation.cancelled() {
            return Err(Halt::Cancelled);
        }

        Ok(())
    }

    async fn refs(&self) -> Result<RefState, TrunkError> {
        let location = self.location.clone();
        self.activity
            .spawn_blocking(move || RefState::read(&git2::Repository::open(location)?))
            .await
            .map_err(|error| {
                TrunkError::new(
                    Code::SpawnError,
                    format!("Ref state could not be read: {error}"),
                )
            })?
    }

    async fn fetch(&self, remote: &RemoteToCheck) -> Result<(), TrunkError> {
        let location = self.location.clone();
        let mut git = self
            .activity
            .run_blocking(move || Ok(UserGit::in_dir(location)))
            .await?;
        git.args(FETCH);
        if remote.writes_only_copies {
            git.args(PRUNE);
        }
        git.args(["--", &remote.name.0]);
        for (name, value) in ASKING_NOBODY {
            git.env(name, value);
        }

        ReservedGit::start(git, self.reservation)?
            .finish_within(self.service.deadline)
            .await
    }

    fn record(
        &mut self,
        remote: &RemoteName,
        result: Result<Fetched, TrunkError>,
    ) -> Result<(), Halt> {
        let check = Check {
            interval: self.interval,
            result,
        };
        let recorded = self
            .service
            .record(self.cache, self.session, remote, check)?;
        self.outcomes.push(recorded);

        Ok(())
    }
}
