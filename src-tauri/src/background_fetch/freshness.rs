use std::hash::BuildHasher;
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;

use super::DEFAULT_FETCH_INTERVAL;
use super::clock::{Moment, whole_ms};
use super::report::{Outcome, RemoteOutcome};
use crate::repo_path::RepoPath;
use crate::state::{RepoSession, SessionId};

const MAX_BACKOFF: Duration = Duration::from_mins(15);
const MOST_DOUBLINGS: u32 = 20;
const LARGEST_JITTER_PERCENT: u32 = 20;

#[derive(Default)]
pub(super) struct Freshness {
    last: Option<Attempt>,
    last_success: Option<Moment>,
    failures: u32,
    retry_at: Option<Moment>,
    fresh_until: Option<Moment>,
    jitter: std::collections::hash_map::RandomState,
}

struct Attempt {
    at: Moment,
    check: Check,
}

pub(super) struct Check {
    pub(super) interval: Duration,
    pub(super) result: Result<Fetched, TrunkError>,
}

pub(super) enum Fetched {
    Changed,
    Unchanged,
}

#[derive(Clone, Hash, PartialEq, Eq)]
pub(super) struct FreshnessKey {
    pub(super) path: RepoPath,
    pub(super) session: SessionId,
    pub(super) remote: RemoteName,
}

impl FreshnessKey {
    pub(super) const fn repo_session(&self) -> RepoSession<'_> {
        RepoSession {
            path: &self.path,
            id: self.session,
        }
    }
}

impl Freshness {
    pub(super) fn record(&mut self, now: Moment, check: Check) {
        match &check.result {
            Ok(_) => {
                self.last_success = Some(now);
                self.failures = 0;
                self.retry_at = None;
            }
            Err(error) if error.code == Code::Cancelled => {}
            Err(_) => {
                self.failures = self.failures.saturating_add(1);
                self.retry_at = Some(now.after(self.retry_delay(now, check.interval)));
            }
        }

        self.fresh_until = None;
        self.last = Some(Attempt { at: now, check });
    }

    pub(super) fn checked_by_user(&mut self, now: Moment) {
        let interval = self
            .last
            .as_ref()
            .map_or(DEFAULT_FETCH_INTERVAL, |last| last.check.interval);

        self.record(
            now,
            Check {
                interval,
                result: Ok(Fetched::Unchanged),
            },
        );
        self.fresh_until = Some(now.after(interval));
    }

    pub(super) fn deferred(&self, now: Moment) -> Option<Outcome> {
        if self.fresh_until.is_some_and(|until| until > now) {
            Some(Outcome::SkippedFresh)
        } else if self.retry_at.is_some_and(|retry| retry > now) {
            Some(Outcome::SkippedBackoff)
        } else {
            None
        }
    }

    /// `Unchanged` for a remote whose first check is still running.
    pub(super) fn outcome(&self) -> Outcome {
        self.last
            .as_ref()
            .map_or(Outcome::Unchanged, |last| last.check.outcome())
    }

    pub(super) fn response(&self, remote: &RemoteName, outcome: Outcome) -> RemoteOutcome {
        let failure = self
            .last
            .as_ref()
            .and_then(|last| last.check.result.as_ref().err());

        RemoteOutcome {
            remote: remote.clone(),
            outcome,
            last_attempt_ms: self.last.as_ref().map(|last| last.at.as_ms()),
            last_success_ms: self.last_success.map(Moment::as_ms),
            retry_at_ms: self.retry_at.map(Moment::as_ms),
            error_code: failure.map(|failure| failure.code),
            error_message: failure.map(|failure| failure.message.clone()),
        }
    }

    fn retry_delay(&self, now: Moment, interval: Duration) -> Duration {
        let ceiling = interval
            .saturating_mul(1 << self.failures.min(MOST_DOUBLINGS))
            .min(MAX_BACKOFF.max(interval));
        let floor = ceiling
            .saturating_sub(ceiling / 100 * LARGEST_JITTER_PERCENT)
            .max(interval);
        let spread = whole_ms(ceiling.saturating_sub(floor));
        let jitter = self.jitter.hash_one((now, self.failures)) % (spread + 1);

        floor + Duration::from_millis(jitter)
    }
}

impl Check {
    const fn outcome(&self) -> Outcome {
        match &self.result {
            Ok(Fetched::Changed) => Outcome::Changed,
            Ok(Fetched::Unchanged) => Outcome::Unchanged,
            Err(error) => match error.code {
                Code::Cancelled => Outcome::Cancelled,
                Code::TimedOut => Outcome::TimedOut,
                _ => Outcome::Failed,
            },
        }
    }
}

#[cfg(test)]
mod tests;
