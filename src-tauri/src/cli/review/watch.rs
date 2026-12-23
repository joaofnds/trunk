//! `trunk review watch`: wait for changes to the reviews an agent can read and
//! report each one.

#[cfg(unix)]
mod change;
#[cfg(unix)]
mod compare;
#[cfg(unix)]
mod snapshot;

use super::output::Format;
#[cfg(unix)]
use super::output::print;
#[cfg(unix)]
use change::WatchChange;
use std::io::Write;
use std::path::Path;
use trunk_git::error::{Code, TrunkError};
use trunk_review::reviewdb::Store;
#[cfg(unix)]
use trunk_review::reviewdb::ids::ReviewId;

/// Wait on the store's doorbell and report changes to the reviews visible to the agent.
///
/// As text it writes one review id per changed review, and as JSON one
/// self-contained event per change with its full data, so a harness never
/// refetches. An unsent review's edits wake the process and write nothing.
///
/// # Errors
///
/// Returns `store_newer` when a newer Trunk has migrated the store, `io_error` once
/// nobody reads what it writes, and whatever reading the store returns.
#[cfg(unix)]
pub fn watch(
    store: &Store,
    canonical: &Path,
    format: Format,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    use trunk_review::reviewdb::events::{self, StoreEvent};

    // Subscribe before the baseline: a commit before the baseline is already
    // inside it, and one after leaves a queued ring, so no ordering loses a change.
    let events = events::subscribe(store.data_dir())?;
    let mut seen = snapshot::read(store, canonical)?;

    // The readiness line: a harness (and the tests) must know the doorbell
    // is bound before mutating, or the change precedes the watch.
    print(out, &format!("# watching {}\n", canonical.display()))?;

    while let Some(event) = events.recv() {
        if event == StoreEvent::Refused {
            return Err(TrunkError::new(
                Code::StoreNewer,
                "the store was migrated by a newer Trunk, so restart this watch with that binary",
            ));
        }

        let current = snapshot::read(store, canonical)?;
        print(out, &report(&compare::compare(&seen, &current), format)?)?;
        seen = current;
    }

    Ok(())
}

#[cfg(unix)]
fn report(changes: &[WatchChange], format: Format) -> Result<String, TrunkError> {
    match format {
        Format::Json => changes.iter().map(super::json::line).collect(),
        Format::Text => {
            let mut reviews: Vec<&ReviewId> = changes.iter().map(WatchChange::review).collect();
            reviews.dedup();

            Ok(reviews
                .into_iter()
                .flat_map(|id| [id.as_str(), "\n"])
                .collect())
        }
    }
}

/// # Errors
///
/// Always returns `unsupported`: `watch` is unix-only today.
#[cfg(not(unix))]
pub fn watch(
    _store: &Store,
    _canonical: &Path,
    _format: Format,
    _out: &mut dyn Write,
) -> Result<(), TrunkError> {
    Err(TrunkError::new(
        Code::Unsupported,
        "watch is not supported on this platform yet",
    ))
}

#[cfg(all(test, unix))]
mod tests;
