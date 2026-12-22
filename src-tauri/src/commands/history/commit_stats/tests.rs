use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use trunk_git::error::Code;

use super::super::fixture::{HistoryFixture, activity, cache, source, stats};
use super::*;
use crate::state::{GraphRebuild, RefVisibilityState, StatsCache};

#[test]
fn a_count_limits_stats_to_the_requested_rows() {
    let fixture = HistoryFixture::with_rows(5);

    let result = fixture.request(1, Some(2));

    assert_eq!(result, fixture.stats_for(1..3));
}

#[test]
fn an_omitted_count_requests_one_full_page() {
    let fixture = HistoryFixture::with_rows(201);

    let result = fixture.request(0, None);

    assert_eq!(result, fixture.stats_for(0..PAGE));
}

#[test]
fn an_oversized_count_stops_at_one_page() {
    let fixture = HistoryFixture::with_rows(201);

    let result = fixture.request(0, Some(usize::MAX));

    assert_eq!(result, fixture.stats_for(0..PAGE));
}

#[test]
fn a_zero_count_returns_no_stats_without_computing() {
    let fixture = HistoryFixture::with_rows(1);

    let result = fixture.request(0, Some(0));

    assert!(result.is_empty());
}

#[test]
fn a_maximum_offset_returns_no_stats() {
    let fixture = HistoryFixture::with_rows(1);

    let result = fixture.request(usize::MAX, Some(usize::MAX));

    assert!(result.is_empty());
}

#[test]
fn stats_completed_across_a_revision_change_are_reused() {
    let cache = cache();
    let stored = CommitStatsCache(Mutex::new(StatsCache::default()));
    let visibility = RefVisibilityState::default();
    let computations = AtomicUsize::new(0);

    let stale = tauri::async_runtime::block_on(cached_commit_stats(
        "/repo",
        0,
        None,
        None,
        &cache,
        &stored,
        |oids| {
            let computed = stats(oids[0].clone());
            let cache = &cache;
            let visibility = &visibility;
            let computations = &computations;
            async move {
                computations.fetch_add(1, Ordering::Relaxed);
                GraphRebuild::new(activity(), cache, visibility)
                    .rebuild("/repo".into(), || Ok(source()))
                    .await?;
                Ok(computed)
            }
        },
    ))
    .unwrap_err();
    let reused = tauri::async_runtime::block_on(cached_commit_stats(
        "/repo",
        0,
        None,
        None,
        &cache,
        &stored,
        |oids| {
            computations.fetch_add(1, Ordering::Relaxed);
            std::future::ready(Ok(stats(oids[0].clone())))
        },
    ))
    .unwrap();

    assert_eq!(stale.code, Code::GraphChanged);
    assert_eq!(
        computations.load(Ordering::Relaxed),
        1,
        "immutable stats were recomputed after the graph revision changed"
    );
    assert_eq!(reused.values().next().unwrap().insertions, 7);
}

#[test]
fn stats_from_a_closed_opening_session_are_discarded() {
    let cache = cache();
    let stored = CommitStatsCache(Mutex::new(StatsCache::default()));
    let visibility = RefVisibilityState::default();

    let stale = tauri::async_runtime::block_on(cached_commit_stats(
        "/repo",
        0,
        None,
        None,
        &cache,
        &stored,
        |oids| {
            let computed = stats(oids[0].clone());
            let cache = &cache;
            let stored = &stored;
            let visibility = &visibility;
            async move {
                cache.forget("/repo");
                stored.0.lock().unwrap().forget("/repo");
                cache.open_session("/repo");
                GraphRebuild::new(activity(), cache, visibility)
                    .rebuild("/repo".into(), || Ok(source()))
                    .await?;
                Ok(computed)
            }
        },
    ))
    .unwrap_err();

    assert_eq!(stale.code, Code::NotOpen);
    assert!(
        stored
            .0
            .lock()
            .unwrap()
            .get("/repo", "0000000000000000000000000000000000000001")
            .is_none()
    );
}

#[test]
fn detail_stats_from_a_closed_opening_session_are_discarded() {
    let cache = cache();
    let stored = CommitStatsCache(Mutex::new(StatsCache::default()));
    let oid = "0000000000000000000000000000000000000001";
    let computed = stats(oid.to_owned()).remove(oid).unwrap();

    let stale = tauri::async_runtime::block_on(cached_commit_stat(
        "/repo",
        oid.parse().unwrap(),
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
