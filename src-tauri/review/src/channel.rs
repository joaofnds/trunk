use serde::{Deserialize, Serialize};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Human,
    Agent,
}

impl Channel {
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
