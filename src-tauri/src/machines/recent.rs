//! The repositories a sharing machine lists as recent, as the viewing machine takes
//! them in: each checked as a path there and named as the window names it.

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::answer::{NOT_UNDERSTOOD, said};
use super::window::{ENDED_UNANSWERED, asked_and_answered};
use super::{Answer, Name, Question, Refused, Unreached};

/// What a machine says of the repositories it lists as recent, as the window shows it.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Recent {
    /// It shares, and lists `repositories`, less `dropped` entries that were no path
    /// a repository there can have, or past the most the window takes.
    Sharing {
        repositories: Vec<Repository>,
        dropped: usize,
    },
    /// The window was told it is not connected, and offers to reconnect.
    NotConnected,
    /// This Trunk reaches no machine.
    Unavailable,
    /// It could not be reached, for `reason`, which `why` says.
    Unreached { reason: Unreached, why: String },
    /// It was asked, and the answer was a failure, which `why` says.
    Failed { why: String },
}

/// A repository a machine lists as recent.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "RepositoryThere")]
pub(crate) struct Repository {
    /// The repository as the window names it, `tailnet://<machine><path>`.
    pub name: String,
    /// Its path on its machine.
    pub path: String,
}

impl Recent {
    /// What `machine` answered when asked for its recent repositories.
    #[must_use]
    pub(crate) fn answered(machine: &str, answer: Answer) -> Self {
        let listed = match answer {
            Ok(Value::Array(listed)) => listed,
            Ok(_) => {
                return Self::Failed {
                    why: NOT_UNDERSTOOD.into(),
                };
            }
            Err(rejected) => {
                return Self::Failed {
                    why: said(&rejected),
                };
            }
        };
        let mut repositories: Vec<Repository> = listed
            .iter()
            .filter_map(|entry| repository(machine, entry))
            .collect();
        repositories.truncate(MOST);

        Self::Sharing {
            dropped: listed.len() - repositories.len(),
            repositories,
        }
    }

    /// Why a machine was not asked.
    #[must_use]
    pub(crate) fn refused(refused: Refused) -> Self {
        match refused {
            Refused::Unavailable => Self::Unavailable,
            Refused::Lost => Self::NotConnected,
            Refused::Unreached { reason, why } => Self::Unreached { reason, why },
        }
    }
}

/// The most recent repositories the window takes from one machine.
const MOST: usize = 1000;

/// `entry` as a repository on `machine`, `None` when it is no path a repository there
/// can have.
fn repository(machine: &str, entry: &Value) -> Option<Repository> {
    let path = entry.as_str()?;

    Some(Repository {
        name: Name { machine, path }.checked()?,
        path: path.into(),
    })
}

/// The repositories `machine` lists as recent, each named as the window opens it, or
/// why it lists none. It connects as a repository there would, and opens none.
///
/// It runs on the blocking pool, since it waits for the connection.
#[tauri::command]
pub(crate) async fn machine_recent_repositories<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
    machine: String,
) -> Result<Recent, TrunkError> {
    activity
        .run_blocking(move || {
            let answered = asked_and_answered(
                &app,
                Question {
                    machine: &machine,
                    command: "recent_repositories",
                    arguments: Map::new(),
                },
            );
            Ok(match answered {
                Err(refused) => Recent::refused(refused),
                Ok(None) => Recent::Failed {
                    why: ENDED_UNANSWERED.into(),
                },
                Ok(Some(answer)) => Recent::answered(&machine, answer),
            })
        })
        .await
}

#[cfg(test)]
mod tests;
