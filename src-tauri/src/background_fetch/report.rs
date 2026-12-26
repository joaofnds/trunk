use serde::Serialize;
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;
use ts_rs::TS;

use crate::state::ReconciledGraph;

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq, TS)]
#[ts(rename = "FetchOutcome")]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Changed,
    #[default]
    Unchanged,
    SkippedFresh,
    SkippedBusy,
    SkippedOperation,
    SkippedBackoff,
    Failed,
    Cancelled,
    TimedOut,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(rename = "RemoteFetchOutcome")]
pub struct RemoteOutcome {
    pub remote: RemoteName,
    pub outcome: Outcome,
    pub last_attempt_ms: Option<u64>,
    pub last_success_ms: Option<u64>,
    pub retry_at_ms: Option<u64>,
    pub error_code: Option<Code>,
    pub error_message: Option<String>,
}

#[derive(Debug, Serialize, TS)]
pub struct FetchReport {
    pub outcome: Outcome,
    pub remotes: Vec<RemoteOutcome>,
    pub graph_error: Option<Code>,
    pub graph_rebuilds: u32,
}

impl FetchReport {
    pub(super) const fn skipped(outcome: Outcome) -> Self {
        Self {
            outcome,
            remotes: Vec::new(),
            graph_error: None,
            graph_rebuilds: 0,
        }
    }

    pub(super) fn of(remotes: Vec<RemoteOutcome>) -> Self {
        Self {
            outcome: combined_outcome(&remotes),
            remotes,
            graph_error: None,
            graph_rebuilds: 0,
        }
    }

    pub(super) fn count_reconciled(
        &mut self,
        reconciled: &Result<Option<ReconciledGraph>, TrunkError>,
    ) {
        match reconciled {
            Ok(Some(_)) => self.count_rebuild(),
            Ok(None) => {}
            Err(error) if error.code == Code::NotOpen => {}
            Err(error) => self.graph_error = Some(error.code),
        }
    }

    fn count_rebuild(&mut self) {
        self.graph_rebuilds += 1;
        if self.outcome == Outcome::Unchanged {
            self.outcome = Outcome::Changed;
        }
    }
}

fn combined_outcome(remotes: &[RemoteOutcome]) -> Outcome {
    [
        Outcome::Cancelled,
        Outcome::TimedOut,
        Outcome::Failed,
        Outcome::Changed,
        Outcome::Unchanged,
        Outcome::SkippedBackoff,
        Outcome::SkippedFresh,
    ]
    .into_iter()
    .find(|outcome| remotes.iter().any(|remote| remote.outcome == *outcome))
    .unwrap_or(Outcome::Unchanged)
}
