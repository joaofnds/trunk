use serde::Serialize;
use ts_rs::TS;

pub(super) const ONLY_ON_MACOS: &str = "sharing is available on macOS";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingKind")]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum Kind {
    OtherSystem,
    Unavailable { reasons: Vec<String> },
    BlockedByMapping { port: u16, mapping: String },
    BlockedBySquatter { squatter: String },
    TurnedOffInLoginItems,
    Off,
    On,
    OnNotAnswering { stopped: String },
    PartlyOn,
}

impl Kind {
    /// Why sharing cannot be turned on from here.
    pub(super) fn refusal(&self) -> Option<String> {
        let why = match self {
            Self::Off | Self::OnNotAnswering { .. } | Self::PartlyOn => return None,
            Self::Unavailable { reasons } => return Some(reasons.join(", ")),
            Self::OtherSystem => ONLY_ON_MACOS,
            Self::BlockedByMapping { .. } => "the sharing port is mapped to something else",
            Self::BlockedBySquatter { .. } => "something else holds the listener's port",
            Self::TurnedOffInLoginItems => "it is turned off in Login Items",
            Self::On => "it is on",
        };

        Some(why.to_owned())
    }
}
