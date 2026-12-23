use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whether a human comment reaches the agent now or waits for the user to send.
///
/// A held comment waits in the review's batch. A comment submitted to send
/// still joins a batch the review already holds, as GitHub's pending review
/// does, so a batch always lands together.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum Delivery {
    Send,
    Hold,
}
