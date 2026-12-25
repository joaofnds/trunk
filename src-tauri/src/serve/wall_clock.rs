use std::time::SystemTime;

#[expect(clippy::disallowed_methods, reason = "this is the real wall clock")]
pub(super) fn now() -> SystemTime {
    SystemTime::now()
}
