use std::path::Path;

use trunk_git::error::TrunkError;

use crate::reviewdb::ids::ReviewId;
use crate::reviewdb::{Store, reviews};
use crate::snapshot_pins;

/// Deletes the review, then unpins the snapshots only its threads kept.
///
/// # Errors
///
/// Returns whatever the store returns when the delete fails.
pub fn delete_review(
    store: &Store,
    repo_path: &Path,
    id: &ReviewId,
    now: i64,
) -> Result<(), TrunkError> {
    store.write(|conn| reviews::delete(conn, repo_path, id))?;
    snapshot_pins::sweep_or_report(store, repo_path, now);

    Ok(())
}
