use std::path::PathBuf;
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};

use super::freshness::{Check, FetchFailure};
use super::report::{Outcome, RemoteOutcome};
use super::session::Session;
use super::{BackgroundFetch, fetch_head};
use crate::activity::Activity;
use crate::fetch_worker::WorkerRequest;
use crate::ref_state::RefState;
use crate::remote_ops::RemoteReservation;

const WORKER_DEADLINE: Duration = Duration::from_secs(60);

/// Why the remotes left in the list go unchecked.
pub(super) enum Halt {
    SessionClosed,
    Cancelled,
    RefsUnreadable { code: Code },
}

/// Checks a repository's remotes one after another, each adding to the `FETCH_HEAD` the
/// ones before it wrote.
pub(super) struct RemoteChecks<'a> {
    pub(super) activity: &'a Activity,
    pub(super) service: &'a BackgroundFetch,
    pub(super) session: Session<'a>,
    pub(super) reservation: &'a RemoteReservation<'a>,
    pub(super) location: PathBuf,
    pub(super) fetch_head: PathBuf,
    pub(super) interval: u64,
    pub(super) fetch_head_started: bool,
    pub(super) outcomes: Vec<RemoteOutcome>,
}

impl RemoteChecks<'_> {
    pub(super) async fn run(&mut self, remotes: Vec<(String, Vec<String>)>) -> Result<(), Halt> {
        for (remote, config) in remotes {
            self.check(&remote, config).await?;
        }

        Ok(())
    }

    async fn check(&mut self, remote: &str, config: Vec<String>) -> Result<(), Halt> {
        if let Some(deferred) = self.service.deferred(self.session, remote, &config)? {
            self.outcomes.push(deferred);
            return Ok(());
        }

        let before = match self.refs().await {
            Ok(before) => before,
            Err(error) => {
                let code = error.code;
                self.record(remote, Outcome::Failed, Some(error.into()), config)?;
                return Err(Halt::RefsUnreadable { code });
            }
        };
        let downloaded = self.download(remote).await;
        let changed = self.refs().await.is_ok_and(|after| after != before);

        let (outcome, failure) = match downloaded {
            Ok(()) if changed => (Outcome::Changed, None),
            Ok(()) => (Outcome::Unchanged, None),
            Err(failure) => (failure_outcome(&failure.primary), Some(failure)),
        };
        self.record(remote, outcome, failure, config)?;
        if outcome == Outcome::Cancelled {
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

    async fn download(&mut self, remote: &str) -> Result<(), Box<FetchFailure>> {
        let earlier = if self.fetch_head_started {
            fetch_head::read(self.activity, self.fetch_head.clone()).await?
        } else {
            Vec::new()
        };
        let request = WorkerRequest {
            path: self.location.to_string_lossy().into_owned(),
            remote: remote.to_owned(),
            append_fetch_head: self.fetch_head_started,
        };

        match self
            .service
            .worker
            .run(&request, self.reservation, WORKER_DEADLINE)
            .await
        {
            Ok(answer) => {
                self.fetch_head_started |= answer.metadata_written;
                Ok(answer.result?)
            }
            Err(primary) => {
                let restored =
                    fetch_head::restore(self.activity, self.fetch_head.clone(), earlier).await;
                Err(Box::new(FetchFailure {
                    primary,
                    metadata: restored.err(),
                }))
            }
        }
    }

    fn record(
        &mut self,
        remote: &str,
        outcome: Outcome,
        failure: Option<Box<FetchFailure>>,
        config: Vec<String>,
    ) -> Result<(), Halt> {
        let check = Check {
            interval: self.interval,
            outcome,
            failure,
            config,
        };
        let recorded = self.service.record(self.session, remote, check)?;
        self.outcomes.push(recorded);

        Ok(())
    }
}

const fn failure_outcome(error: &TrunkError) -> Outcome {
    match error.code {
        Code::Cancelled => Outcome::Cancelled,
        Code::TimedOut => Outcome::TimedOut,
        Code::UnsupportedTransport => Outcome::Unsupported,
        _ => Outcome::Failed,
    }
}
