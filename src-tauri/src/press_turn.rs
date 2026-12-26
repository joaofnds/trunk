use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};

/// The longest one press may take, its git runs together, since a served window
/// can ask for any span of any file.
const PRESS_DEADLINE: Duration = Duration::from_secs(30);

pub(crate) struct Press {
    /// Names the press in the message of a timeout.
    pub doing: &'static str,
    pub timed_out: Code,
}

/// Runs `running` on the repository at `dir` once no other press runs there, within
/// [`PRESS_DEADLINE`], so a served window cannot start git runs without bound.
pub(crate) async fn in_turn<T>(
    dir: &Path,
    Press { doing, timed_out }: Press,
    running: impl Future<Output = Result<T, TrunkError>>,
) -> Result<T, TrunkError> {
    let turn = turn_on(dir);
    let _turn = turn.lock().await;

    tokio::time::timeout(PRESS_DEADLINE, running)
        .await
        .unwrap_or_else(|_| {
            Err(TrunkError::new(
                timed_out,
                format!(
                    "{doing} ran past {} seconds and was stopped.",
                    PRESS_DEADLINE.as_secs()
                ),
            ))
        })
}

fn turn_on(dir: &Path) -> Arc<tokio::sync::Mutex<()>> {
    static TURNS: LazyLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> =
        LazyLock::new(Mutex::default);

    TURNS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(dir.to_path_buf())
        .or_default()
        .clone()
}

#[cfg(test)]
mod tests;
