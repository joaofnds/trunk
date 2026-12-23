//! Telling the app when the repository changed on disk.

use std::io;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::thread;

use trunk_watch::batch::Batch;
use trunk_watch::error::WatchError;
use trunk_watch::git_dirs::PathKind;
use trunk_watch::registration;
use trunk_watch::watch::Watch;

/// What a watch tells the app.
#[derive(Debug)]
pub enum Report {
    /// The repository changed in a way the app shows.
    Changed,
    /// The index changed, and nothing else the app shows, as when the app stages.
    IndexChanged,
    /// The watch could not start, so no change will be reported.
    Unavailable(WatchError),
}

impl Report {
    fn of(batch: &Batch) -> Self {
        if batch.is_only(PathKind::Index) {
            Self::IndexChanged
        } else {
            Self::Changed
        }
    }
}

/// Watches the repository at `root` on a thread of its own, which nothing waits for, and
/// calls `tell` with each report until `tell` breaks, as it does once nobody listens.
///
/// # Errors
///
/// Returns the error the system gave when the thread would not start.
pub fn start(
    root: PathBuf,
    mut tell: impl FnMut(Report) -> ControlFlow<()> + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("watch".to_owned())
        .spawn(move || match Watch::of(&root, registration::register) {
            Ok(watch) => watch.follow(|batch| tell(Report::of(&batch))),
            Err(error) => {
                let _ = tell(Report::Unavailable(error));
            }
        })?;

    Ok(())
}

#[cfg(test)]
mod tests;
