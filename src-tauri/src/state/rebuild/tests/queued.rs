use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};
use trunk_git::error::Code;

use trunk_git::graph_input::GraphSource;

use super::*;
use crate::repo_path::fixture::REPO;
use crate::state::GraphCache;
use crate::state::fixture::{
    HeldRebuild, activity, cache_holding, read_undisturbed, tagged_graph,
    two_root_source_with_topic_tip,
};

type Queued<'a> = Pin<Box<dyn Future<Output = Result<(), TrunkError>> + 'a>>;

fn a_rebuild<'a>(
    cache: &'a PublishedGraphs,
    visibility: &'a RefVisibilityState,
    ran: &Arc<AtomicBool>,
) -> Queued<'a> {
    let ran = Arc::clone(ran);
    Box::pin(async move {
        GraphRebuild::new(activity(), cache, visibility)
            .rebuild(REPO.clone(), move || {
                ran.store(true, Ordering::Release);
                Ok(read_undisturbed(GraphSource::default()))
            })
            .await
            .map(drop)
    })
}

fn a_rebuild_in_the_current_session<'a>(
    cache: &'a PublishedGraphs,
    visibility: &'a RefVisibilityState,
    ran: &Arc<AtomicBool>,
) -> Queued<'a> {
    let ran = Arc::clone(ran);
    let session = cache.session_id(&REPO).unwrap();
    Box::pin(async move {
        GraphRebuild::new(activity(), cache, visibility)
            .rebuild_in_session(REPO.clone(), session, move || {
                ran.store(true, Ordering::Release);
                Ok(read_undisturbed(GraphSource::default()))
            })
            .await
            .map(drop)
    })
}

fn assert_waiting(queued: &mut Queued<'_>) {
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(queued.as_mut().poll(&mut context), Poll::Pending));
}

type Queue =
    for<'a> fn(&'a PublishedGraphs, &'a RefVisibilityState, &Arc<AtomicBool>) -> Queued<'a>;

fn assert_the_running_capture_is_published_first(queue: Queue) {
    let cache = Arc::new(cache_holding(tagged_graph("before")));
    let visibility = Arc::new(RefVisibilityState::default());
    let running = HeldRebuild::start(&cache, &visibility, two_root_source_with_topic_tip());
    let mut queued = queue(&cache, &visibility, &Arc::default());
    assert_waiting(&mut queued);

    let published = running.finish().unwrap();
    tauri::async_runtime::block_on(queued).unwrap();

    assert_eq!(
        published.layout().commits.len(),
        2,
        "the queued rebuild discarded the capture already in flight"
    );
    assert!(cache.snapshot(&REPO).unwrap().layout().commits.is_empty());
}

#[test]
fn a_queued_rebuild_lets_the_running_capture_publish() {
    assert_the_running_capture_is_published_first(a_rebuild);
}

#[test]
fn a_queued_session_rebuild_lets_the_running_capture_publish() {
    assert_the_running_capture_is_published_first(a_rebuild_in_the_current_session);
}

fn assert_reopening_drops_the_queued_rebuild(queue: Queue) {
    let cache = PublishedGraphs::new(GraphCache::default());
    cache.open_session(&REPO);
    let gate = tauri::async_runtime::block_on(cache.lock_rebuild(&REPO));
    let visibility = RefVisibilityState::default();
    let ran = Arc::new(AtomicBool::new(false));
    let mut queued = queue(&cache, &visibility, &ran);
    assert_waiting(&mut queued);

    cache.forget(&REPO);
    cache.open_session(&REPO);
    drop(gate);
    let error = tauri::async_runtime::block_on(queued).unwrap_err();

    assert_eq!(error.code, Code::NotOpen);
    assert!(
        !ran.load(Ordering::Acquire),
        "the closed session's queued closure ran in the reopened session"
    );
    assert!(cache.snapshot(&REPO).is_none());
}

#[test]
fn a_queued_rebuild_does_not_run_once_its_repository_reopens() {
    assert_reopening_drops_the_queued_rebuild(a_rebuild);
}

#[test]
fn a_queued_session_rebuild_does_not_run_once_its_repository_reopens() {
    assert_reopening_drops_the_queued_rebuild(a_rebuild_in_the_current_session);
}
