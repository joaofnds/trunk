use tauri::{AppHandle, Runtime, State};
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::GitPath;
use trunk_git::line_origin::{OriginOptions, Refusal};
use trunk_git::line_span::LineSpan;
use trunk_git::object_id::ObjectId;
use trunk_git::rev_spec::RevSpec;

use super::on_repository::blocking;
use super::shown_side::shown_of;
use crate::blame::line_credit::{CreditQuery, LineCredits, credit};
use crate::blame::{Detection, IgnoreLists, RememberedBlames};
use crate::press_turn::{Press, in_turn};
use crate::repo_path::RepoPath;
use crate::shown_lines::ShownLines;
use crate::shown_side::Side;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn line_credits<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    side: RevSpec,
    file_path: GitPath,
    lines: LineSpan,
    ignore_whitespace: bool,
    shown_id: Option<ObjectId>,
    ignore_lists: IgnoreLists,
    detection: Detection,
    state: State<'_, RepoState>,
    remembered: State<'_, RememberedBlames>,
    app: AppHandle<R>,
) -> Result<LineCredits, TrunkError> {
    let Some(file_path) = file_path.as_text().map(str::to_owned) else {
        return Ok(LineCredits::Refused {
            reason: Refusal::PathNotUtf8,
        });
    };

    let side = Side::try_from(side)?;
    let dir = state.snapshot().path_for(&path)?.to_path_buf();

    let press = async {
        let shown = shown_of(&activity, &path, &dir, side, &app).await?;
        let query = CreditQuery {
            shown: ShownLines {
                shown,
                path: file_path,
                lines,
                shown_id,
                origin: OriginOptions { ignore_whitespace },
            },
            ignore_lists,
            detection,
        };

        let origins = {
            let (dir, shown) = (dir.clone(), query.shown.clone());
            blocking(&activity, move || shown.origins(&dir)).await?
        };
        match origins {
            Ok(origins) => credit(&remembered, &dir, &query, origins).await,
            Err(reason) => Ok(LineCredits::Refused { reason }),
        }
    };
    in_turn(
        &dir,
        Press {
            doing: "Reading who wrote these lines",
            timed_out: Code::BlameTimeout,
        },
        press,
    )
    .await
}
