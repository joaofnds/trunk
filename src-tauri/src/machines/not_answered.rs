use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::answer::{NOT_UNDERSTOOD, said};
use super::{Answer, Refused, Unreached};

const ENDED_UNANSWERED: &str = "the connection ended before it answered";

/// Why the window has no answer to what it asked of a machine.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum NotAnswered {
    NotConnected,
    Unavailable,
    Unreached { reason: Unreached, why: String },
    Failed { why: String },
}

impl From<Refused> for NotAnswered {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::Unavailable => Self::Unavailable,
            Refused::Lost => Self::NotConnected,
            Refused::Unreached { reason, why } => Self::Unreached { reason, why },
        }
    }
}

/// What `understood` makes of the machine's answer, or why there is none. `asked` holds
/// nothing when the connection ended first.
pub(super) fn answer_to<T>(
    asked: Result<Option<Answer>, Refused>,
    understood: impl FnOnce(Value) -> Option<T>,
) -> Result<T, NotAnswered> {
    let failed = |why: String| NotAnswered::Failed { why };

    match asked? {
        None => Err(failed(ENDED_UNANSWERED.into())),
        Some(Err(rejected)) => Err(failed(said(&rejected))),
        Some(Ok(answer)) => understood(answer).ok_or_else(|| failed(NOT_UNDERSTOOD.into())),
    }
}

#[cfg(test)]
mod tests;
