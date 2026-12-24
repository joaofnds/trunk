use serde::{Deserialize, Serialize};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use crate::channel::Channel;

/// Where a thread stands. `Open` is where it starts, `Addressed` is the agent's claim
/// to have dealt with it, and `Done` and `Dismissed` are how the user settles it.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum ThreadState {
    Open,
    Addressed,
    Done,
    Dismissed,
}

impl ThreadState {
    pub const ALL: [Self; 4] = [Self::Open, Self::Addressed, Self::Done, Self::Dismissed];

    /// Whether a thread in this state waits on nobody. One that is not settled still
    /// needs the user.
    #[must_use]
    pub const fn is_settled(self) -> bool {
        match self {
            Self::Open | Self::Addressed => false,
            Self::Done | Self::Dismissed => true,
        }
    }

    /// The state a thread in this one moves to when `by` asks for `next`.
    ///
    /// The user settles a thread, reopens it, or rejects the agent's claim. The agent
    /// claims an open thread and nothing else. Asking for the state a thread is already
    /// in is refused too, so a second claim fails and names the state it found.
    ///
    /// # Errors
    ///
    /// Returns `illegal_transition`, naming the current state, when `by` may not
    /// make that move.
    pub(crate) fn transition(self, next: Self, by: Channel) -> Result<Self, TrunkError> {
        use Channel::{Agent, Human};
        use ThreadState::{Addressed, Dismissed, Done, Open};

        let legal = matches!(
            (by, self, next),
            (Human, Open | Addressed, Done | Dismissed)
                | (Human, Addressed | Done | Dismissed, Open)
                | (Agent, Open, Addressed)
        );

        if !legal {
            return Err(TrunkError::new(
                Code::IllegalTransition,
                format!("thread is {}", self.as_str()),
            ));
        }

        Ok(next)
    }

    /// The states `by` may move a thread in this one to, the ones that settle it first
    /// and reopening it last, which is the order the user is offered them in.
    #[must_use]
    pub fn allowed_transitions(self, by: Channel) -> Vec<Self> {
        use ThreadState::{Addressed, Dismissed, Done, Open};

        [Done, Dismissed, Open, Addressed]
            .into_iter()
            .filter(|&next| self.transition(next, by).is_ok())
            .collect()
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Addressed => "addressed",
            Self::Done => "done",
            Self::Dismissed => "dismissed",
        }
    }
}

#[cfg(test)]
mod tests;
