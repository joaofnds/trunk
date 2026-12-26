use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::not_answered::{NotAnswered, answer_to};
use super::window::asked_and_answered;
use super::{Answer, Name, Question, Refused};

pub(super) const LISTS_RECENT: &str = "recent_repositories";

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Recent {
    Sharing {
        repositories: Vec<Repository>,
        dropped: usize,
    },
    #[serde(untagged)]
    NotAnswered(NotAnswered),
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "RepositoryThere")]
pub(crate) struct Repository {
    pub name: String,
    pub path: String,
}

impl Recent {
    #[must_use]
    pub(crate) fn answered(machine: &str, asked: Result<Option<Answer>, Refused>) -> Self {
        answer_to(asked, |answer| Self::sharing(machine, &answer)).unwrap_or_else(Self::NotAnswered)
    }

    fn sharing(machine: &str, answer: &Value) -> Option<Self> {
        let listed = answer.as_array()?;
        let mut repositories: Vec<Repository> = listed
            .iter()
            .filter_map(|entry| repository(machine, entry))
            .collect();
        repositories.truncate(MOST);

        Some(Self::Sharing {
            dropped: listed.len() - repositories.len(),
            repositories,
        })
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
            let asked = asked_and_answered(
                &app,
                Question {
                    machine: &machine,
                    command: LISTS_RECENT,
                    arguments: Map::new(),
                },
            );

            Ok(Recent::answered(&machine, asked))
        })
        .await
}

#[cfg(test)]
mod tests;
