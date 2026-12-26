use tauri::{AppHandle, Runtime, State};
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::GitPath;
use trunk_git::line_origin::{OriginOptions, Refusal};
use trunk_git::line_span::LineSpan;
use trunk_git::object_id::ObjectId;
use trunk_git::rev_spec::RevSpec;

use crate::commands::on_repository::blocking;
use crate::commands::shown_side::shown_of;
use crate::file_history::press::{HistoryPress, press_of};
use crate::press_turn::{Press, in_turn};
use crate::repo_path::RepoPath;
use crate::shown_lines::ShownLines;
use crate::shown_side::Side;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn history_press<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    side: RevSpec,
    file_path: GitPath,
    lines: LineSpan,
    ignore_whitespace: bool,
    shown_id: Option<ObjectId>,
    state: State<'_, RepoState>,
    app: AppHandle<R>,
) -> Result<HistoryPress, TrunkError> {
    let Some(file_path) = file_path.as_text().map(str::to_owned) else {
        return Ok(HistoryPress::Refused {
            reason: Refusal::PathNotUtf8,
        });
    };

    let side = Side::try_from(side)?;
    let dir = state.snapshot().path_for(&path)?.to_path_buf();

    let press = async {
        let shown = shown_of(&activity, &path, &dir, side, &app).await?;
        let shown_lines = ShownLines {
            shown,
            path: file_path,
            lines,
            shown_id,
            origin: OriginOptions { ignore_whitespace },
        };
        let dir = dir.clone();
        blocking(&activity, move || press_of(&dir, &shown_lines)).await
    };
    in_turn(
        &dir,
        Press {
            doing: "Following these lines",
            timed_out: Code::FileHistoryTimeout,
        },
        press,
    )
    .await
}
