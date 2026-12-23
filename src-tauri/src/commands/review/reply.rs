use std::path::Path;

use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, now_secs, replies};

use super::repo_reviews::RepoReviews;

/// Add a human-attributed reply to a thread. A UI write always records
/// `Channel::Human` — the CLI is the only writer that may ever record
/// `Channel::Agent` (spec §2).
///
/// # Errors
///
/// Returns `not_found` when `thread_id` names no thread in this repo, and
/// whatever the store returns when the write fails.
pub fn add_reply_inner(
    store: &Store,
    repo_path: &Path,
    thread_id: &str,
    text: &str,
    delivery: trunk_review::delivery::Delivery,
    now: i64,
) -> Result<String, TrunkError> {
    store.write(|tx| {
        replies::add(
            tx,
            repo_path,
            thread_id,
            text,
            trunk_review::channel::Channel::Human,
            delivery,
            now,
        )
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn add_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    thread_id: String,
    text: String,
    delivery: trunk_review::delivery::Delivery,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            add_reply_inner(store, repo, &thread_id, &text, delivery, now_secs()).map(|_| ())
        })
        .await
}

/// Edit a reply's text.
///
/// No `_inner` seam here, unlike `add_reply_inner`/`set_thread_state_inner`:
/// those hardcode `Channel::Human` (a command-layer rule worth testing on its
/// own), while this command adds no logic beyond the write — `replies::edit`
/// already does the full refusal check and is exercised directly in
/// `test_reviewdb.rs`.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn edit_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    text: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| replies::edit(tx, repo, &id, &text, now_secs()))
        })
        .await
}

/// No `_inner` seam here either, for the same reason as `edit_reply`:
/// `replies::delete` carries the whole refusal check and is tested directly.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| store.write(|tx| replies::delete(tx, repo, &id)))
        .await
}

/// Record that the review panel showed the user these agent replies.
///
/// It announces the change only when one of them was unseen, so a panel
/// reporting the same replies again does not refresh every view of the
/// repository.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn mark_replies_seen<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    ids: Vec<String>,
    app: AppHandle<R>,
) -> Result<usize, TrunkError> {
    let repo_reviews = RepoReviews::open(&activity, &app, &path).await?;
    let changed = repo_reviews
        .run(move |store, repo| {
            store.write_if(
                |tx| replies::mark_seen(tx, repo, &ids),
                |changed| *changed > 0,
            )
        })
        .await?;
    if changed > 0 {
        repo_reviews.announce();
    }

    Ok(changed)
}
