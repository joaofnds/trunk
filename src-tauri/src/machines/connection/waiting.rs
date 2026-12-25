use serde_json::Value;

use super::rejections::mismatch;
use crate::machines::Answer;

pub(super) type Answered = Box<dyn FnOnce(Answer) + Send>;

pub(crate) type AssetAnswered = Box<dyn FnOnce(Result<Vec<u8>, Value>) + Send>;

pub(super) enum Waiting {
    Command(Answered),
    Asset(AssetAnswered),
}

impl Waiting {
    pub(super) fn answer(self, answer: Answer) {
        match self {
            Self::Command(answered) => answered(answer),
            Self::Asset(answered) => answered(answer.and_then(|_| Err(mismatch()))),
        }
    }

    pub(super) fn bytes(self, bytes: Vec<u8>) {
        match self {
            Self::Command(answered) => answered(Err(mismatch())),
            Self::Asset(answered) => answered(Ok(bytes)),
        }
    }
}
