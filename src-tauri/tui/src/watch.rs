use std::io;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::thread;

use trunk_watch::batch::Batch;
use trunk_watch::error::WatchError;
use trunk_watch::git_dirs::PathKind;
use trunk_watch::registration;
use trunk_watch::watch::Watch;

#[derive(Debug)]
pub enum Report {
    Changed,
    IndexChanged,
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
