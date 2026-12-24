use serde::{Deserialize, Serialize};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

/// Who wrote a thread or a reply, told by the way it came in: the window for `Human`,
/// the CLI for `Agent`.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Human,
    Agent,
}

impl Channel {
    /// Text the agent wrote is not edited from the window.
    ///
    /// # Errors
    ///
    /// Returns `not_editable` for the agent's text.
    pub(crate) fn require_editable(self) -> Result<(), TrunkError> {
        match self {
            Self::Human => Ok(()),
            Self::Agent => Err(TrunkError::new(
                Code::NotEditable,
                "agent-attributed text is not editable from the UI",
            )),
        }
    }
}
