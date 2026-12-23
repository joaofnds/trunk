use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_review::anchor::Anchor;
use trunk_review::content_pin::Selection;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::now_secs;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::{self, CurrentFileComment};
use trunk_review::target::{Scope, Target};

use super::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn add_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    text: String,
    anchor: Anchor,
    cached_excerpt: String,
    delivery: Delivery,
    whole_file: bool,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let new = NewThread {
        text,
        target: Target::Diff {
            anchor,
            scope: Scope::of_flag(whole_file),
        },
        cached_excerpt: Some(cached_excerpt),
        delivery,
    };

    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| submission::submit(store, repo, new, now_secs()).map(drop))
        .await
}

/// Comment on a line range of a tracked file's current content, or on the whole of it,
/// when the range the view sent only says how long the file was when it was opened.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn add_current_file_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    start_line: u32,
    end_line: u32,
    text: String,
    delivery: Delivery,
    whole_file: bool,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let selection = if whole_file {
        Selection::WholeFile
    } else {
        Selection::Lines {
            start: start_line,
            end: end_line,
        }
    };
    let comment = CurrentFileComment {
        file_path,
        selection,
        text,
        delivery,
    };

    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            submission::submit_on_current_file(store, repo, comment, now_secs()).map(drop)
        })
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn add_commit_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    commit_oid: CommitId,
    text: String,
    delivery: Delivery,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let new = NewThread {
        text,
        target: Target::Commit(commit_oid.to_string()),
        cached_excerpt: None,
        delivery,
    };

    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| submission::submit(store, repo, new, now_secs()).map(drop))
        .await
}
