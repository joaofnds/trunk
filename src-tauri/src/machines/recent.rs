use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::answer::{NOT_UNDERSTOOD, said};
use super::window::{ENDED_UNANSWERED, asked_and_answered};
use super::{Answer, Name, Question, Refused, Unreached};

pub(super) const LISTS_RECENT: &str = "recent_repositories";

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Recent {
    Sharing {
        repositories: Vec<Repository>,
        dropped: usize,
    },
    NotConnected,
    Unavailable,
    Unreached {
        reason: Unreached,
        why: String,
    },
    Failed {
        why: String,
    },
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "RepositoryThere")]
pub(crate) struct Repository {
    pub name: String,
    pub path: String,
}

impl Recent {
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

    #[must_use]
    pub(crate) fn refused(refused: Refused) -> Self {
        match refused {
            Refused::Unavailable => Self::Unavailable,
            Refused::Lost => Self::NotConnected,
            Refused::Unreached { reason, why } => Self::Unreached { reason, why },
        }
    }
}

const MOST: usize = 1000;

fn repository(machine: &str, entry: &Value) -> Option<Repository> {
    let path = entry.as_str()?;

    Some(Repository {
        name: Name { machine, path }.checked()?,
        path: path.into(),
    })
}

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
                    command: LISTS_RECENT,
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
