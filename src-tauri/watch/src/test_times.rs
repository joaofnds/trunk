use std::time::Duration;

pub(crate) const fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}
