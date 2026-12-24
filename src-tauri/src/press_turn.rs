use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};

/// The longest one press may take, its git runs together, since a served window
/// can ask for any span of any file.
const PRESS_DEADLINE: Duration = Duration::from_secs(30);

/// Runs `press` on the repository at `dir` once no other press runs there, within
/// [`PRESS_DEADLINE`], so a served window cannot start git runs without bound.
/// `doing` names the press in the timeout's message.
///
/// # Errors
///
/// Returns `blame_timeout` when `press` runs past the deadline, and otherwise what
/// `press` returns. A blocking task `press` waits on runs on to its end, so the turn
/// is what bounds how many run at once.
pub(crate) async fn in_turn<T>(
    dir: &Path,
    doing: &str,
    press: impl Future<Output = Result<T, TrunkError>>,
) -> Result<T, TrunkError> {
    let turn = turn_on(dir);
    let _turn = turn.lock().await;

    tokio::time::timeout(PRESS_DEADLINE, press)
        .await
        .unwrap_or_else(|_| {
            Err(TrunkError::new(
                Code::BlameTimeout,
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
