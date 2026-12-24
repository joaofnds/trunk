//! A folder on a sharing machine, as the viewing machine takes it in: the folder and
//! each subfolder checked as a path there and named as the window names it.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::answer::{NOT_UNDERSTOOD, said};
use super::window::{ENDED_UNANSWERED, asked_and_answered};
use super::{Answer, Name, Question, Refused, Unreached};

/// What a machine says of one of its folders, as the window shows it.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "FolderThere")]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Folder {
    /// The folder at `path`, named `name` as the window opens it when it is a
    /// `repository`, with its subfolders newest first, less `dropped` ones that were
    /// no folder a repository there can be in, or past the most the window takes.
    Listed {
        name: String,
        path: String,
        repository: bool,
        entries: Vec<Entry>,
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

/// A subfolder of a folder on a machine.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "EntryThere")]
pub(crate) struct Entry {
    /// The subfolder as the window names it, `tailnet://<machine><path>`.
    pub name: String,
    /// Its path on its machine.
    pub path: String,
    /// Whether it is a repository.
    pub repository: bool,
    /// Whether Finder hides it there.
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

/// A subfolder as the machine answered it.
#[derive(Deserialize)]
struct Subfolder {
    name: String,
    repository: bool,
    hidden: bool,
    modified: u64,
}

impl Folder {
    /// What `machine` answered when asked for a folder.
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

/// The most subfolders the window takes from one folder, the newest ones.
const MOST: usize = 5000;

/// `subfolder` of `folder`, `None` when it is no subfolder a repository there can be: a
/// name that is empty, `.` or `..`, holds a `/`, or makes a path the window does not take.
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

/// The subfolders of `folder` on `machine`, its home when `None`, each named as the
/// window opens it, or why it lists none. It connects as a repository there would,
/// and opens none.
///
/// It runs on the blocking pool, since it waits for the connection.
#[tauri::command]
pub(crate) async fn machine_folder<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
    machine: String,
    folder: Option<String>,
) -> Result<Folder, TrunkError> {
    activity
        .run_blocking(move || {
            let mut arguments = Map::new();
            if let Some(folder) = folder {
                arguments.insert("folder".into(), Value::String(folder));
            }
            let answered = asked_and_answered(
                &app,
                Question {
                    machine: &machine,
                    command: "folder_entries",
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
