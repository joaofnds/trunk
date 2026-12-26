use std::time::Duration;

use trunk_git::error::{Code, TrunkError};

use crate::background_fetch::freshness::{Check, Fetched};

const INTERVAL: Duration = Duration::from_millis(100);

pub(super) fn failed() -> Check {
    ended(Err(TrunkError::new(
        Code::RemoteError,
        "no such repository",
    )))
}

pub(super) const fn found(fetched: Fetched) -> Check {
    ended(Ok(fetched))
}

const fn ended(result: Result<Fetched, TrunkError>) -> Check {
    Check {
        interval: INTERVAL,
        result,
    }
}

pub(super) fn cancelled() -> Check {
    ended(Err(TrunkError::new(Code::Cancelled, "cancelled")))
}
