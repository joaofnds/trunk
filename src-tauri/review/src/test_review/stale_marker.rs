use crate::reviewdb::ids::ThreadId;
use crate::reviewdb::{Store, sqlite_error};

/// Marks a thread as a staleness pass would, whatever its code reads now.
///
/// # Panics
///
/// Panics when the store takes no write.
pub fn mark_stale(store: &Store, thread: &ThreadId) {
    store
        .write(|transaction| {
            transaction
                .execute("UPDATE threads SET stale = 1 WHERE id = ?1", [thread])
                .map_err(sqlite_error)
        })
        .unwrap();
}
