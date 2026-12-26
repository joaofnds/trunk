use std::path::Path;

use trunk_git::error::TrunkError;
use trunk_lib::commands::review::RenderedThread;
use trunk_review::contents::{StoredContents, StoredReviews};
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::ids::ReviewId;

pub(crate) fn rendered_threads(
    store: &Store,
    canonical: &Path,
    review_id: Option<&ReviewId>,
) -> Result<Vec<RenderedThread>, TrunkError> {
    let stored = match review_id {
        Some(id) => Some(StoredContents::of_review(store, canonical, id.clone())?),
        None => StoredReviews::read(store, canonical)?.active,
    };
    let Some(stored) = stored else {
        return Ok(Vec::new());
    };

    Ok(stored
        .threads
        .into_iter()
        .map(|thread| RenderedThread::of(thread, stored.batch_held))
        .collect())
}
