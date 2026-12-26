use std::hash::BuildHasher;

use trunk_git::error::TrunkError;
use trunk_git::remote_name::RemoteName;

use super::DEFAULT_FETCH_INTERVAL_MS;
use super::report::{Outcome, RemoteOutcome};
use crate::repo_path::RepoPath;
use crate::state::{RepoSession, SessionId};

pub(super) const MAX_BACKOFF_MS: u64 = 15 * 60_000;

#[derive(Default)]
pub(super) struct Freshness {
    pub(super) outcome: Outcome,
    pub(super) interval: u64,
    pub(super) manual_fresh_until: u64,
    pub(super) attempt: Option<u64>,
    pub(super) success: Option<u64>,
    pub(super) failures: u32,
    pub(super) retry: u64,
    pub(super) failure: Option<TrunkError>,
    pub(super) jitter: std::collections::hash_map::RandomState,
}

pub(super) struct Check {
    pub(super) interval: u64,
    pub(super) outcome: Outcome,
    pub(super) failure: Option<TrunkError>,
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
    pub(super) fn record(
        &mut self,
        now: u64,
        Check {
            interval,
            outcome,
            failure,
        }: Check,
    ) {
        self.outcome = outcome;
        self.interval = interval;
        self.manual_fresh_until = 0;
        self.attempt = Some(now);
        self.failure = failure;
        if matches!(outcome, Outcome::Changed | Outcome::Unchanged) {
            self.success = Some(now);
            self.failures = 0;
            self.retry = 0;
        } else if outcome != Outcome::Cancelled {
            self.failures = self.failures.saturating_add(1);
            let factor = 1_u64 << self.failures.min(20);
            let ceiling = interval
                .saturating_mul(factor)
                .min(MAX_BACKOFF_MS.max(interval));
            self.retry = now.saturating_add(self.retry_delay(ceiling));
        }
    }

    pub(super) fn checked_by_user(&mut self, now: u64) {
        let interval = if self.interval == 0 {
            DEFAULT_FETCH_INTERVAL_MS
        } else {
            self.interval
        };

        self.record(
            now,
            Check {
                interval,
                outcome: Outcome::Unchanged,
                failure: None,
            },
        );
        self.manual_fresh_until = now.saturating_add(interval);
    }

    fn retry_delay(&self, ceiling: u64) -> u64 {
        let floor = ceiling.saturating_sub(ceiling / 5).max(self.interval);
        let spread = ceiling - floor;
        floor + self.jitter.hash_one((self.attempt, self.failures)) % (spread + 1)
    }

    pub(super) fn response(&self, remote: &RemoteName, outcome: Outcome) -> RemoteOutcome {
        RemoteOutcome {
            remote: remote.clone(),
            outcome,
            last_attempt_ms: self.attempt,
            last_success_ms: self.success,
            retry_at_ms: (self.retry > 0).then_some(self.retry),
            error_code: self.failure.as_ref().map(|failure| failure.code),
            error_message: self.failure.as_ref().map(|failure| failure.message.clone()),
        }
    }

    pub(super) const fn deferred(&self, now: u64) -> Option<Outcome> {
        if self.manual_fresh_until > now {
            Some(Outcome::SkippedFresh)
        } else if self.retry > now {
            Some(Outcome::SkippedBackoff)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
