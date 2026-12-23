use std::sync::Mutex;

use trunk_git::error::Code;

use super::super::fixture::{cache, source_commit, stats};
use super::*;
use crate::state::StatsCache;

#[test]
fn detail_stats_from_a_closed_opening_session_are_discarded() {
    let cache = cache();
    let stored = CommitStatsCache(Mutex::new(StatsCache::default()));
    let oid = source_commit();
    let computed = stats(oid).remove(&oid).unwrap();

    let stale = tauri::async_runtime::block_on(cached_commit_stat(
        "/repo",
        oid,
        &cache,
        &stored,
        || async {
            cache.forget("/repo");
            stored.0.lock().unwrap().forget("/repo");
            cache.open_session("/repo");
            Ok(computed)
        },
    ));

    assert_eq!(stale.unwrap_err().code, Code::NotOpen);
    assert!(stored.0.lock().unwrap().get("/repo", oid).is_none());
}
