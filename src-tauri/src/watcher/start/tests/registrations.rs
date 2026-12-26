use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use notify::RecommendedWatcher;

/// How long a held registration waits for its release. It bounds a stalled
/// test and never decides a pass.
const STALL: Duration = Duration::from_secs(10);

pub(super) trait Registration:
    FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()> + Send + 'static
{
}

impl<F> Registration for F where
    F: FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()> + Send + 'static
{
}

pub(super) fn held(result: notify::Result<()>) -> (Sender<()>, impl Registration) {
    let (release, released) = mpsc::channel::<()>();

    (release, move |_: &mut RecommendedWatcher, _: &[PathBuf]| {
        let _ = released.recv_timeout(STALL);
        result
    })
}

pub(super) fn failing(_: &mut RecommendedWatcher, _: &[PathBuf]) -> notify::Result<()> {
    Err(notify::Error::generic("registration failed"))
}

pub(super) fn registering() -> impl Registration {
    |_: &mut RecommendedWatcher, _: &[PathBuf]| Ok(())
}
