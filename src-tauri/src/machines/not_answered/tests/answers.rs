use crate::machines::not_answered::{NotAnswered, answer_to};
use crate::machines::{Answer, Refused};

pub(super) fn why_not(asked: Result<Option<Answer>, Refused>) -> NotAnswered {
    answer_to(asked, |answer| answer.as_u64()).unwrap_err()
}

pub(super) fn failed(why: &str) -> NotAnswered {
    NotAnswered::Failed { why: why.into() }
}
