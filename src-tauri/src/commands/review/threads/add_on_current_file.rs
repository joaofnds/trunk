use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::line_span::LineSpan;
use trunk_review::content_pin::Selection;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::now_secs;
use trunk_review::submission::{self, CurrentFileComment};

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn add_current_file_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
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
        Selection::Lines(LineSpan::try_from(start_line..=end_line)?)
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
