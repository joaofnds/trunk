//! Checking a repository's remotes on a timer, without the user asking for it.

mod clock;
mod fetch_head;
mod freshness;
mod remote_checks;
mod report;
mod session;
mod worker;
mod worktrees;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};
use trunk_git::fetch::FetchPreflight;

use clock::Clock;
use freshness::{Check, Freshness, FreshnessKey};
use remote_checks::{Halt, RemoteChecks};
pub use report::FetchReport;
pub(crate) use report::{Outcome, RemoteOutcome};
use session::Session;
use worker::FetchWorker;
use worktrees::OpenWorktrees;

use crate::remote_ops::{RemoteReservation, RemoteTarget};
use crate::state::{CommitCache, RefVisibilityState, RepoState, RunningOp};

pub(crate) const DEFAULT_FETCH_INTERVAL_MS: u64 = 60_000;

pub struct BackgroundFetch {
    worker: FetchWorker,
    freshness: Mutex<HashMap<FreshnessKey, Freshness>>,
    clock: Clock,
}

impl Default for BackgroundFetch {
    fn default() -> Self {
        Self {
            worker: FetchWorker::new(std::env::current_exe().ok()),
            freshness: Mutex::default(),
            clock: Clock::default(),
        }
    }
}

impl BackgroundFetch {
    #[must_use]
    pub fn new(executable: PathBuf) -> Self {
        Self {
            worker: FetchWorker::new(Some(executable)),
            freshness: Mutex::default(),
            clock: Clock::default(),
        }
    }

    /// Drive retry and manual freshness observations without a wall-clock wait.
    ///
    /// # Panics
    ///
    /// Panics when the clock lock is poisoned.
    #[cfg(any(test, feature = "test-util"))]
    pub fn set_time_ms(&self, now: u64) {
        self.clock.fix(now);
    }

    /// # Panics
    ///
    /// Panics when the freshness lock is poisoned.
    pub(crate) fn forget(&self, path: &str) {
        self.freshness
            .lock()
            .unwrap()
            .retain(|key, _| key.path != path);
    }

    /// Notes that a fetch or a pull the user ran just checked `remote`, unless the
    /// repository closed since `session`.
    ///
    /// # Panics
    ///
    /// Panics when the freshness lock is poisoned.
    pub(crate) fn checked_by_user(
        &self,
        path: &str,
        session: u64,
        remote: &str,
        cache: &CommitCache,
    ) {
        let session = Session {
            cache,
            path,
            id: session,
        };

        self.with_freshness(session, remote, Freshness::checked_by_user);
    }

    /// The current per-remote freshness, including a just-completed manual check.
    ///
    /// # Panics
    ///
    /// Panics when the freshness lock is poisoned.
    #[must_use]
    pub(crate) fn report(&self, path: &str, session: u64) -> FetchReport {
        let mut remotes = self
            .freshness
            .lock()
            .unwrap()
            .iter()
            .filter(|(key, _)| key.path == path && key.session == session)
            .map(|(key, value)| value.response(&key.remote, value.outcome))
            .collect::<Vec<_>>();
        remotes.sort_by(|left, right| left.remote.cmp(&right.remote));
        FetchReport::of(remotes)
    }

    /// What `remote` answers without being asked, when it was checked too recently or keeps
    /// failing.
    fn deferred(
        &self,
        session: Session<'_>,
        remote: &str,
        config: &[String],
    ) -> Result<Option<RemoteOutcome>, Halt> {
        self.with_freshness(session, remote, |freshness, now| {
            freshness
                .deferred(now, config)
                .map(|outcome| freshness.response(remote, outcome))
        })
        .ok_or(Halt::SessionClosed)
    }

    fn record(
        &self,
        session: Session<'_>,
        remote: &str,
        check: Check,
    ) -> Result<RemoteOutcome, Halt> {
        let outcome = check.outcome;
        self.with_freshness(session, remote, |freshness, now| {
            freshness.record(now, check);
            freshness.response(remote, outcome)
        })
        .ok_or(Halt::SessionClosed)
    }

    /// What `act` answers from the remote's record, or `None` when the session is over,
    /// tested under the lock `forget` takes so a closed repository leaves no record behind.
    fn with_freshness<T>(
        &self,
        session: Session<'_>,
        remote: &str,
        act: impl FnOnce(&mut Freshness, u64) -> T,
    ) -> Option<T> {
        let mut records = self.freshness.lock().unwrap();
        if !session.is_open() {
            return None;
        }

        let now = self.clock.now();
        let freshness = records
            .entry(FreshnessKey {
                path: session.path.to_owned(),
                session: session.id,
                remote: remote.to_owned(),
            })
            .or_default();
        let answer = act(freshness, now);
        drop(records);

        Some(answer)
    }
}

/// Shared application state used while checking remotes and publishing refs.
pub(crate) struct FetchContext<'a, R: Runtime> {
    pub activity: &'a crate::activity::Activity,
    pub state: &'a RepoState,
    pub cache: &'a CommitCache,
    pub running: &'a RunningOp,
    pub visibility: &'a RefVisibilityState,
    pub service: &'a BackgroundFetch,
    pub app: &'a AppHandle<R>,
}

impl<R: Runtime> FetchContext<'_, R> {
    const fn session<'a>(&'a self, path: &'a str, id: u64) -> Session<'a> {
        Session {
            cache: self.cache,
            path,
            id,
        }
    }
}

/// Check configured remotes and reconcile affected open worktrees.
///
/// # Errors
/// Returns an error for a closed session or unreadable initial configuration.
/// Failures after a worker starts are reported after reconciling partial updates.
///
/// # Panics
/// Panics when a shared state lock is poisoned.
pub(crate) async fn fetch<R: Runtime>(
    path: &str,
    interval_ms: u64,
    context: FetchContext<'_, R>,
) -> Result<FetchReport, TrunkError> {
    let id = context
        .cache
        .session_id(path)
        .ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository is closed"))?;
    let session = context.session(path, id);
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
        || session.is_open(),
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
        session,
        reservation: &reservation,
        location,
        fetch_head: preflight.fetch_head,
        interval: interval_ms.max(1),
        fetch_head_started: false,
        outcomes: Vec::new(),
    };
    let halted = checks.run(preflight.remotes).await;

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
