use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

/// Long enough that only a hang reaches it, on a machine running every suite at once,
/// and short of the runner's own limit, so a hang is reported with what was awaited.
pub const DEADLINE: Duration = Duration::from_mins(1);

/// # Panics
///
/// When `wait` has not ended by [`DEADLINE`].
pub fn before_the_deadline<T: Send + 'static>(
    what: &str,
    wait: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (done, waited) = channel();
    thread::spawn(move || done.send(wait()));

    waited
        .recv_timeout(DEADLINE)
        .unwrap_or_else(|_| panic!("waited a minute and it did not happen: {what}"))
}
