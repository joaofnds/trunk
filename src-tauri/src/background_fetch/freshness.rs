use std::hash::BuildHasher;

use trunk_git::error::TrunkError;

use super::DEFAULT_FETCH_INTERVAL_MS;
use super::report::{Outcome, RemoteOutcome};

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
    pub(super) unsupported_config: Option<Vec<String>>,
    pub(super) failure: Option<Box<FetchFailure>>,
    pub(super) jitter: std::collections::hash_map::RandomState,
}

/// What one check of a remote found, and the settings it ran under.
pub(super) struct Check {
    pub(super) interval: u64,
    pub(super) outcome: Outcome,
    pub(super) failure: Option<Box<FetchFailure>>,
    pub(super) config: Vec<String>,
}

pub(super) struct FetchFailure {
    pub(super) primary: TrunkError,
    pub(super) metadata: Option<TrunkError>,
}

impl From<TrunkError> for Box<FetchFailure> {
    fn from(primary: TrunkError) -> Self {
        Self::new(FetchFailure {
            primary,
            metadata: None,
        })
    }
}

#[derive(Clone, Hash, PartialEq, Eq)]
pub(super) struct FreshnessKey {
    pub(super) path: String,
    pub(super) session: u64,
    pub(super) remote: String,
}

impl Freshness {
    pub(super) fn record(
        &mut self,
        now: u64,
        Check {
            interval,
            outcome,
            failure,
            config,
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
            self.unsupported_config = None;
        } else if outcome == Outcome::Unsupported {
            self.unsupported_config = Some(config);
            self.retry =
                now.saturating_add(self.retry_delay(MAX_BACKOFF_MS.max(interval), interval, now));
        } else if outcome != Outcome::Cancelled {
            self.unsupported_config = None;
            self.failures = self.failures.saturating_add(1);
            let factor = 1_u64 << self.failures.min(20);
            let ceiling = interval
                .saturating_mul(factor)
                .min(MAX_BACKOFF_MS.max(interval));
            self.retry = now.saturating_add(self.retry_delay(ceiling, interval, now));
        }
    }

    /// Records a check the user ran, which the next timed check within the interval need not
    /// repeat.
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
                config: Vec::new(),
            },
        );
        self.manual_fresh_until = now.saturating_add(interval);
    }

    fn retry_delay(&self, ceiling: u64, interval: u64, now: u64) -> u64 {
        let floor = ceiling.saturating_sub(ceiling / 5).max(interval);
        let spread = ceiling - floor;
        floor + self.jitter.hash_one((now, self.failures)) % (spread + 1)
    }

    pub(super) fn response(&self, remote: &str, outcome: Outcome) -> RemoteOutcome {
        RemoteOutcome {
            remote: remote.to_owned(),
            outcome,
            last_attempt_ms: self.attempt,
            last_success_ms: self.success,
            retry_at_ms: (self.retry > 0).then_some(self.retry),
            error_code: self.failure.as_ref().map(|failure| failure.primary.code),
            error_message: self
                .failure
                .as_ref()
                .map(|failure| failure.primary.message.clone()),
            metadata_error_code: self
                .failure
                .as_ref()
                .and_then(|failure| failure.metadata.as_ref())
                .map(|error| error.code),
            metadata_error_message: self
                .failure
                .as_ref()
                .and_then(|failure| failure.metadata.as_ref())
                .map(|error| error.message.clone()),
        }
    }

    pub(super) fn deferred(&self, now: u64, config: &[String]) -> Option<Outcome> {
        if self.manual_fresh_until > now {
            Some(Outcome::SkippedFresh)
        } else if self.retry > now && self.unsupported_config.as_deref() == Some(config) {
            Some(Outcome::Unsupported)
        } else if self.retry > now && self.unsupported_config.is_none() {
            Some(Outcome::SkippedBackoff)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
