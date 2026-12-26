use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use trunk_git::error::Code;

use super::super::fixture::{
    HistoryFixture, activity, cache, revision_of, source, source_commit, stats,
};
use super::*;
use crate::repo_path::fixture::REPO;
use crate::state::fixture::read_undisturbed;
use crate::state::{GraphRebuild, RefVisibilityState, StatsCache};

#[test]
fn a_count_limits_stats_to_the_requested_rows() {
    let fixture = HistoryFixture::with_rows(5);

    let result = fixture.request(1, 2);

    assert_eq!(result, fixture.stats_for(1..3));
}

#[test]
fn an_oversized_count_stops_at_one_page() {
    let fixture = HistoryFixture::with_rows(201);

    let result = fixture.request(0, usize::MAX);

    assert_eq!(result, fixture.stats_for(0..PAGE));
}

#[test]
fn a_zero_count_returns_no_stats_without_computing() {
    let fixture = HistoryFixture::with_rows(1);

    let result = fixture.request(0, 0);

    assert!(result.is_empty());
}

#[test]
fn a_maximum_offset_returns_no_stats() {
    let fixture = HistoryFixture::with_rows(1);

    let result = fixture.request(usize::MAX, usize::MAX);

    assert!(result.is_empty());
}

#[test]
fn stats_completed_across_a_revision_change_are_reused() {
    let cache = cache();
    let stored = CommitStatsCache(Mutex::new(StatsCache::default()));
    let visibility = RefVisibilityState::default();
    let computations = AtomicUsize::new(0);

    let stale = tauri::async_runtime::block_on(cached_commit_stats(
        &REPO,
        &first_row(&cache),
        &cache,
        &stored,
        |oids| {
            let computed = stats(oids[0]);
            let cache = &cache;
            let visibility = &visibility;
            let computations = &computations;
            async move {
                computations.fetch_add(1, Ordering::Relaxed);
                GraphRebuild::new(activity(), cache, visibility)
                    .rebuild(REPO.clone(), || Ok(read_undisturbed(source())))
                    .await?;
                Ok(computed)
            }
        },
    ))
    .unwrap_err();
    let reused = tauri::async_runtime::block_on(cached_commit_stats(
        &REPO,
        &first_row(&cache),
        &cache,
        &stored,
        |oids| {
            computations.fetch_add(1, Ordering::Relaxed);
            std::future::ready(Ok(stats(oids[0])))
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
        &REPO,
        &first_row(&cache),
        &cache,
        &stored,
        |oids| {
            let computed = stats(oids[0]);
            let cache = &cache;
            let stored = &stored;
            let visibility = &visibility;
            async move {
                cache.forget(&REPO);
                stored.0.lock().unwrap().forget(&REPO);
                cache.open_session(&REPO);
                GraphRebuild::new(activity(), cache, visibility)
                    .rebuild(REPO.clone(), || Ok(read_undisturbed(source())))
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
            .get(&REPO, source_commit())
            .is_none()
    );
}

fn first_row(cache: &PublishedGraphs) -> StatsRange {
    StatsRange {
        offset: 0,
        count: 1,
        revision: revision_of(cache),
    }
}
