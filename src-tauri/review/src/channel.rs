use serde::{Deserialize, Serialize};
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
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Agent => "agent",
        }
    }
}
