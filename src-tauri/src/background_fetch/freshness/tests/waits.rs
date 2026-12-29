use super::checks::failed;
use crate::background_fetch::clock::Moment;
use crate::background_fetch::freshness::Freshness;

pub(super) fn at(ms: u64) -> Moment {
    Moment::from_ms(ms)
}

pub(super) fn wait_after(freshness: &Freshness, checked: Moment) -> u64 {
    freshness.retry_at.unwrap().as_ms() - checked.as_ms()
}

/// The moment the last failure's wait ends.
pub(super) fn fail_repeatedly(freshness: &mut Freshness, times: u32) -> Moment {
    let mut now = at(1_000);
    for _ in 0..times {
        freshness.record(now, failed());
        now = freshness.retry_at.unwrap();
    }

    now
}
