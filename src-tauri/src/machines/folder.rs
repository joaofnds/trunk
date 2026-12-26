use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::answer::{NOT_UNDERSTOOD, said};
use super::window::{ENDED_UNANSWERED, asked_and_answered};
use super::{Answer, Name, Question, Refused, Unreached};

pub(super) const LISTS_A_FOLDER: &str = "folder_entries";

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "FolderThere")]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Folder {
    Listed {
        name: String,
        path: String,
        repository: bool,
        entries: Vec<Entry>,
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
#[ts(rename = "EntryThere")]
pub(crate) struct Entry {
    pub name: String,
    pub path: String,
    pub repository: bool,
    pub hidden: bool,
    /// When it last changed, in seconds since the Unix epoch.
    pub modified: u64,
}

/// The folder as the machine answered it, before anything in it is trusted.
#[derive(Deserialize)]
struct Answered {
    path: String,
    repository: bool,
    entries: Vec<Value>,
}

#[derive(Deserialize)]
struct Subfolder {
    name: String,
    repository: bool,
    hidden: bool,
    modified: u64,
}

impl Folder {
    #[must_use]
    pub(crate) fn answered(machine: &str, answer: Answer) -> Self {
        let answer = match answer {
            Ok(answer) => answer,
            Err(rejected) => {
                return Self::Failed {
                    why: said(&rejected),
                };
            }
        };
        let not_understood = || Self::Failed {
            why: NOT_UNDERSTOOD.into(),
        };
        let Ok(answered) = serde_json::from_value::<Answered>(answer) else {
            return not_understood();
        };

        let folder = Name {
            machine,
            path: &answered.path,
        };
        let Some(name) = folder.checked() else {
            return not_understood();
        };

        let mut entries: Vec<Entry> = answered
            .entries
            .iter()
            .filter_map(|subfolder| entry(&folder, subfolder))
            .collect();
        entries.sort_by(|a, b| {
            b.modified
                .cmp(&a.modified)
                .then_with(|| a.path.cmp(&b.path))
        });
        entries.truncate(MOST);

        Self::Listed {
            name,
            dropped: answered.entries.len() - entries.len(),
            path: answered.path,
            repository: answered.repository,
            entries,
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

const MOST: usize = 5000;

fn entry(folder: &Name<'_>, subfolder: &Value) -> Option<Entry> {
    let subfolder = Subfolder::deserialize(subfolder).ok()?;
    if matches!(subfolder.name.as_str(), "" | "." | "..") || subfolder.name.contains('/') {
        return None;
    }

    let path = format!("{}/{}", folder.path.trim_end_matches('/'), subfolder.name);
    let name = Name {
        machine: folder.machine,
        path: &path,
    };

    Some(Entry {
        name: name.checked()?,
        path,
        repository: subfolder.repository,
        hidden: subfolder.hidden,
        modified: subfolder.modified,
    })
}

/// The subfolders of `folder` on `machine`, each named as the window opens it, or why
/// it lists none. It connects as a repository there would, and opens none.
///
/// It runs on the blocking pool, since it waits for the connection.
#[tauri::command]
pub(crate) async fn machine_folder<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
    machine: String,
    folder: String,
) -> Result<Folder, TrunkError> {
    activity
        .run_blocking(move || {
            let arguments = Map::from_iter([("folder".into(), Value::String(folder))]);
            let answered = asked_and_answered(
                &app,
                Question {
                    machine: &machine,
                    command: LISTS_A_FOLDER,
                    arguments,
                },
            );
            Ok(match answered {
                Err(refused) => Folder::refused(refused),
                Ok(None) => Folder::Failed {
                    why: ENDED_UNANSWERED.into(),
                },
                Ok(Some(answer)) => Folder::answered(&machine, answer),
            })
        })
        .await
}

#[cfg(test)]
mod tests;
