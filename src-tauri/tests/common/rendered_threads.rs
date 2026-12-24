use std::path::Path;

use trunk_git::error::TrunkError;
use trunk_lib::commands::review::RenderedThread;
use trunk_review::contents::StoredContents;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::{Store, reviews};

/// The threads a window shows of the review `review_id` names, else of the active one.
pub(crate) fn rendered_threads(
    store: &Store,
    canonical: &Path,
    review_id: Option<&ReviewId>,
) -> Result<Vec<RenderedThread>, TrunkError> {
    let stored = store.read(|conn| {
        reviews::requested_or_active(conn, canonical, review_id)?
            .map(|id| StoredContents::read(conn, canonical, id))
            .transpose()
    })?;
    let Some(stored) = stored else {
        return Ok(Vec::new());
    };

    Ok(stored
        .threads
        .into_iter()
        .map(|thread| RenderedThread::of(thread, stored.batch_held))
        .collect())
}
