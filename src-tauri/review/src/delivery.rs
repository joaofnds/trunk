use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A comment submitted to send still joins a batch the review already holds, as GitHub's
/// pending review does, so a batch always lands together.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum Delivery {
    Send,
    Hold,
}
