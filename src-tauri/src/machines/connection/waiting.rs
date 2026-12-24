use serde_json::Value;

use super::rejections::mismatch;
use crate::machines::Answer;

/// What a command's answer is handed to.
pub(super) type Answered = Box<dyn FnOnce(Answer) + Send>;

/// What an asset's bytes are handed to, or what its request was rejected with.
pub(crate) type AssetAnswered = Box<dyn FnOnce(Result<Vec<u8>, Value>) + Send>;

/// A request written and not yet answered, with what its answer is handed to.
pub(super) enum Waiting {
    Command(Answered),
    Asset(AssetAnswered),
}

impl Waiting {
    /// Hand over the value or the failure a server answered with. A value is no
    /// answer to a request for an asset.
    pub(super) fn answer(self, answer: Answer) {
        match self {
            Self::Command(answered) => answered(answer),
            Self::Asset(answered) => answered(answer.and_then(|_| Err(mismatch()))),
        }
    }

    /// Hand over the bytes a server answered with, which answer no command.
    pub(super) fn bytes(self, bytes: Vec<u8>) {
        match self {
            Self::Command(answered) => answered(Err(mismatch())),
            Self::Asset(answered) => answered(Ok(bytes)),
        }
    }
}
