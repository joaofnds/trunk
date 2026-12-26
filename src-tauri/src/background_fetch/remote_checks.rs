use std::path::PathBuf;

use trunk_git::error::{Code, TrunkError};
use trunk_git::fetch::RemoteToCheck;
use trunk_git::remote_name::RemoteName;

use super::BackgroundFetch;
use super::freshness::Check;
use super::report::{Outcome, RemoteOutcome};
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
    pub(super) interval: u64,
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
                self.record(name, Outcome::Failed, Some(error))?;
                return Err(Halt::RefsUnreadable { code });
            }
        };
        let fetched = self.fetch(remote).await;
        let changed = self.refs().await.is_ok_and(|after| after != before);

        match fetched {
            Ok(()) if changed => self.record(name, Outcome::Changed, None)?,
            Ok(()) => self.record(name, Outcome::Unchanged, None)?,
            Err(error) => self.record(name, failure_outcome(&error), Some(error))?,
        }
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
            .map_err(|_| TrunkError::new(Code::SpawnError, "Ref state could not be read"))?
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
        outcome: Outcome,
        failure: Option<TrunkError>,
    ) -> Result<(), Halt> {
        let check = Check {
            interval: self.interval,
            outcome,
            failure,
        };
        let recorded = self
            .service
            .record(self.cache, self.session, remote, check)?;
        self.outcomes.push(recorded);

        Ok(())
    }
}

const fn failure_outcome(error: &TrunkError) -> Outcome {
    match error.code {
        Code::Cancelled => Outcome::Cancelled,
        Code::TimedOut => Outcome::TimedOut,
        _ => Outcome::Failed,
    }
}
