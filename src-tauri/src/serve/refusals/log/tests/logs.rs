use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use crate::serve::refusals::log::Refusals;

pub(super) fn log_at(path: &Path) -> Refusals {
    Refusals::at(path.to_owned(), || {
        UNIX_EPOCH + Duration::from_secs(1_700_000_000)
    })
}
