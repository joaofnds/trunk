mod clock;
mod freshness;
mod remote_checks;
mod report;
mod worktrees;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};
use trunk_git::fetch::FetchPreflight;
use trunk_git::remote_name::RemoteName;

use clock::{Clock, Moment};
use freshness::{Check, Freshness, FreshnessKey};
use remote_checks::{Halt, RemoteChecks};
pub use report::FetchReport;
pub(crate) use report::{Outcome, RemoteOutcome};
use worktrees::OpenWorktrees;

use crate::remote_ops::{RemoteReservation, RemoteTarget};
use crate::repo_path::RepoPath;
use crate::state::{PublishedGraphs, RefVisibilityState, RepoSession, RepoState, RunningOp};

const DEFAULT_FETCH_INTERVAL: Duration = Duration::from_secs(60);
const DEADLINE: Duration = Duration::from_secs(60);

pub struct BackgroundFetch {
    freshness: Mutex<HashMap<FreshnessKey, Freshness>>,
    clock: Clock,
    deadline: Duration,
}

impl Default for BackgroundFetch {
    fn default() -> Self {
        Self::giving_up_after(DEADLINE)
    }
}

impl BackgroundFetch {
    /// Checks each remote for at most `deadline`.
    #[must_use]
    pub fn giving_up_after(deadline: Duration) -> Self {
        Self {
            freshness: Mutex::default(),
            clock: Clock::default(),
            deadline,
        }
    }

    /// # Panics
    ///
    /// Panics when the clock lock is poisoned.
    #[cfg(any(test, feature = "test-util"))]
    pub fn set_time_ms(&self, now: u64) {
        self.clock.fix(Moment::from_ms(now));
    }

    pub(crate) fn forget(&self, path: &RepoPath) {
        self.freshness
            .lock()
            .unwrap()
            .retain(|key, _| key.path != *path);
    }

    pub(crate) fn checked_by_user(
        &self,
        cache: &PublishedGraphs,
        session: RepoSession<'_>,
        remote: &RemoteName,
    ) {
        self.with_freshness(cache, session, remote, Freshness::checked_by_user);
    }

    #[must_use]
    pub(crate) fn report(&self, session: RepoSession<'_>) -> FetchReport {
        let mut remotes = self
            .freshness
            .lock()
            .unwrap()
            .iter()
            .filter(|(key, _)| key.repo_session() == session)
            .map(|(key, value)| value.response(&key.remote, value.outcome()))
            .collect::<Vec<_>>();
        remotes.sort_by(|left, right| left.remote.cmp(&right.remote));
        FetchReport::of(remotes)
    }

    fn deferred(
        &self,
        cache: &PublishedGraphs,
        session: RepoSession<'_>,
        remote: &RemoteName,
    ) -> Result<Option<RemoteOutcome>, Halt> {
        self.with_freshness(cache, session, remote, |freshness, now| {
            freshness
                .deferred(now)
                .map(|outcome| freshness.response(remote, outcome))
        })
        .ok_or(Halt::SessionClosed)
    }

    fn record(
        &self,
        cache: &PublishedGraphs,
        session: RepoSession<'_>,
        remote: &RemoteName,
        check: Check,
    ) -> Result<RemoteOutcome, Halt> {
        self.with_freshness(cache, session, remote, |freshness, now| {
            freshness.record(now, check);
            freshness.response(remote, freshness.outcome())
        })
        .ok_or(Halt::SessionClosed)
    }

    /// Tested under the lock `forget` takes, so a closed repository leaves no record
    /// behind.
    fn with_freshness<T>(
        &self,
        cache: &PublishedGraphs,
        session: RepoSession<'_>,
        remote: &RemoteName,
        act: impl FnOnce(&mut Freshness, Moment) -> T,
    ) -> Option<T> {
        let mut records = self.freshness.lock().unwrap();
        if !cache.is_open(session) {
            return None;
        }

        let now = self.clock.now();
        let freshness = records
            .entry(FreshnessKey {
                path: session.path.clone(),
                session: session.id,
                remote: remote.clone(),
            })
            .or_default();
        let answer = act(freshness, now);
        drop(records);

        Some(answer)
    }
}

pub(crate) struct FetchContext<'a, R: Runtime> {
    pub activity: &'a crate::activity::Activity,
    pub state: &'a RepoState,
    pub cache: &'a PublishedGraphs,
    pub running: &'a RunningOp,
    pub visibility: &'a RefVisibilityState,
    pub service: &'a BackgroundFetch,
    pub app: &'a AppHandle<R>,
}

pub(crate) async fn fetch<R: Runtime>(
    path: &RepoPath,
    interval_ms: u64,
    context: FetchContext<'_, R>,
) -> Result<FetchReport, TrunkError> {
    let session = context
        .cache
        .session(path)
        .ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository is closed"))?;
    let worktrees = OpenWorktrees::now(context.state.snapshot(), context.cache);
    let location = worktrees.repositories.path_for(path)?.to_path_buf();

    let preflight = preflight(context.activity, location.clone()).await?;
    if !preflight.clean {
        return Ok(FetchReport::skipped(Outcome::SkippedOperation));
    }

    let reserved = RemoteReservation::acquire_background_checked(
        &context.running.0,
        RemoteTarget {
            path,
            common: &preflight.common,
        },
        || context.cache.is_open(session),
    );
    let reservation = match reserved {
        Ok(reservation) => reservation,
        Err(error) if error.code == Code::OpInProgress => {
            return Ok(FetchReport::skipped(Outcome::SkippedBusy));
        }
        Err(error) => return Err(error),
    };

    let mut checks = RemoteChecks {
        activity: context.activity,
        service: context.service,
        cache: context.cache,
        session,
        reservation: &reservation,
        location,
        interval: Duration::from_millis(interval_ms.max(1)),
        outcomes: Vec::new(),
    };
    let halted = checks.run(&preflight.remotes).await;

    let mut report = FetchReport::of(checks.outcomes);
    match halted {
        Ok(()) => {}
        Err(Halt::SessionClosed | Halt::Cancelled) => report.outcome = Outcome::Cancelled,
        Err(Halt::RefsUnreadable { code }) => report.graph_error = Some(code),
    }
    worktrees
        .reconcile(preflight.common, &context, &mut report)
        .await;

    Ok(report)
}

async fn preflight(
    activity: &crate::activity::Activity,
    location: PathBuf,
) -> Result<FetchPreflight, TrunkError> {
    activity
        .spawn_blocking(move || trunk_git::fetch::preflight(&location))
        .await
        .map_err(|_| TrunkError::new(Code::SpawnError, "Fetch configuration could not be read"))?
}
