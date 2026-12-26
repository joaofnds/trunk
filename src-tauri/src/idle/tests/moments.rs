use std::time::Instant;

#[expect(
    clippy::disallowed_methods,
    reason = "an Instant comes only from the clock, and no test here reads it twice"
)]
pub(super) fn a_moment() -> Instant {
    Instant::now()
}
