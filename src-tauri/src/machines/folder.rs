//! A folder on a sharing machine, as the viewing machine takes it in: the folder and
//! each subfolder checked as a path there and named as the window names it.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::answer::{NOT_UNDERSTOOD, said};
use super::{Answer, Name, Refused, Unreached};

/// What a machine says of one of its folders, as the window shows it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Folder {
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
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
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
    pub fn answered(machine: &str, answer: Answer) -> Self {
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
        let Some(name) = Name::answered_by(machine, &answered.path) else {
            return not_understood();
        };

        let mut entries: Vec<Entry> = answered
            .entries
            .iter()
            .filter_map(|subfolder| entry(machine, &answered.path, subfolder))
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
    pub fn refused(refused: Refused) -> Self {
        match refused {
            Refused::Unavailable => Self::Unavailable,
            Refused::Lost => Self::NotConnected,
            Refused::Unreached { reason, why } => Self::Unreached { reason, why },
        }
    }
}

/// The most subfolders the window takes from one folder, the newest ones.
const MOST: usize = 5000;

/// `subfolder` of the folder at `path` on `machine`, `None` when it is no subfolder a
/// repository there can be: a name that is empty, `.` or `..`, holds a `/`, or makes
/// a path the window does not take.
fn entry(machine: &str, path: &str, subfolder: &Value) -> Option<Entry> {
    let subfolder = Subfolder::deserialize(subfolder).ok()?;
    if matches!(subfolder.name.as_str(), "" | "." | "..") || subfolder.name.contains('/') {
        return None;
    }
    let path = format!("{}/{}", path.trim_end_matches('/'), subfolder.name);

    Some(Entry {
        name: Name::answered_by(machine, &path)?,
        path,
        repository: subfolder.repository,
        hidden: subfolder.hidden,
        modified: subfolder.modified,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn listed(answer: Value) -> Folder {
        Folder::answered("m5p", Ok(answer))
    }

    fn folder(path: &str, entries: Value) -> Value {
        json!({ "path": path, "repository": false, "entries": entries })
    }

    fn subfolder(name: &str, modified: u64) -> Value {
        json!({ "name": name, "repository": false, "hidden": false, "modified": modified })
    }

    fn entry(path: &str, modified: u64) -> Entry {
        Entry {
            name: format!("tailnet://m5p{path}"),
            path: path.into(),
            repository: false,
            hidden: false,
            modified,
        }
    }

    fn entries_and_dropped(folder: Folder) -> (Vec<Entry>, usize) {
        let Folder::Listed {
            entries, dropped, ..
        } = folder
        else {
            panic!("expected a listed folder, got {folder:?}");
        };
        (entries, dropped)
    }

    #[test]
    fn each_subfolder_is_named_on_its_machine_newest_first() {
        let answer = json!({
            "path": "/Users/ada/code",
            "repository": false,
            "entries": [
                { "name": "atlas", "repository": true, "hidden": false, "modified": 10 },
                { "name": ".cache", "repository": false, "hidden": true, "modified": 30 },
                { "name": "trunk", "repository": true, "hidden": false, "modified": 20 }
            ]
        });

        assert_eq!(
            listed(answer),
            Folder::Listed {
                name: "tailnet://m5p/Users/ada/code".into(),
                path: "/Users/ada/code".into(),
                repository: false,
                entries: vec![
                    Entry {
                        hidden: true,
                        ..entry("/Users/ada/code/.cache", 30)
                    },
                    Entry {
                        repository: true,
                        ..entry("/Users/ada/code/trunk", 20)
                    },
                    Entry {
                        repository: true,
                        ..entry("/Users/ada/code/atlas", 10)
                    },
                ],
                dropped: 0,
            }
        );
    }

    #[test]
    fn a_folder_that_is_a_repository_says_so() {
        let answer = json!({ "path": "/Users/ada/code/trunk", "repository": true, "entries": [] });

        let Folder::Listed { repository, .. } = listed(answer) else {
            panic!("expected a listed folder");
        };

        assert!(repository);
    }

    #[test]
    fn a_subfolder_in_the_root_is_one_slash_below_it() {
        let (entries, _) = entries_and_dropped(listed(folder("/", json!([subfolder("Users", 1)]))));

        assert_eq!(entries, [entry("/Users", 1)]);
    }

    #[test]
    fn a_folder_written_with_a_trailing_slash_names_its_subfolders_with_one_slash() {
        let (entries, _) =
            entries_and_dropped(listed(folder("/Users/ada/", json!([subfolder("code", 1)]))));

        assert_eq!(entries, [entry("/Users/ada/code", 1)]);
    }

    #[test]
    fn a_subfolder_whose_name_leads_out_or_breaks_a_line_or_that_is_malformed_is_dropped() {
        let answer = folder(
            "/Users/ada",
            json!([
                subfolder("..", 1),
                subfolder(".", 1),
                subfolder("a/b", 1),
                subfolder("", 1),
                subfolder("line\nbreak", 1),
                { "name": "no times" },
                7,
                subfolder("code", 1)
            ]),
        );

        assert_eq!(
            entries_and_dropped(listed(answer)),
            (vec![entry("/Users/ada/code", 1)], 7)
        );
    }

    #[test]
    fn a_subfolder_whose_path_would_be_too_long_is_dropped() {
        let answer = folder(
            "/Users/ada",
            json!([subfolder(&"a".repeat(1024), 1), subfolder("code", 1)]),
        );

        assert_eq!(
            entries_and_dropped(listed(answer)),
            (vec![entry("/Users/ada/code", 1)], 1)
        );
    }

    #[test]
    fn a_folder_past_its_cap_keeps_the_newest_and_counts_the_rest_as_dropped() {
        let subfolders: Vec<Value> = (0..5003).map(|n| subfolder(&format!("f{n}"), n)).collect();

        let (entries, dropped) = entries_and_dropped(listed(folder("/x", json!(subfolders))));

        assert_eq!(
            (
                entries.len(),
                entries.first().map(|e| e.path.as_str()),
                entries.last().map(|e| e.path.as_str()),
                dropped
            ),
            (5000, Some("/x/f5002"), Some("/x/f3"), 3)
        );
    }

    #[test]
    fn a_folder_whose_path_would_name_another_machine_is_not_understood() {
        assert_eq!(
            listed(folder("-rex/Users/x", json!([]))),
            Folder::Failed {
                why: "it answered with something Trunk does not understand".into()
            }
        );
    }

    #[test]
    fn an_answer_that_is_no_folder_is_not_understood() {
        assert_eq!(
            listed(json!(["/Users/ada"])),
            Folder::Failed {
                why: "it answered with something Trunk does not understand".into()
            }
        );
    }

    #[test]
    fn a_rejected_question_says_what_the_machine_said() {
        let rejected = Value::String(
            trunk_git::error::TrunkError::new("command_failed", "/Users/ada/gone does not exist")
                .to_json(),
        );

        assert_eq!(
            Folder::answered("m5p", Err(rejected)),
            Folder::Failed {
                why: "/Users/ada/gone does not exist".into()
            }
        );
    }

    #[test]
    fn a_question_rejected_in_plain_words_says_those_words() {
        let rejected = Value::String("/Users/ada/gone does not exist".into());

        assert_eq!(
            Folder::answered("m5p", Err(rejected)),
            Folder::Failed {
                why: "/Users/ada/gone does not exist".into()
            }
        );
    }

    #[test]
    fn a_machine_that_was_not_asked_says_why() {
        let unreached = Refused::Unreached {
            reason: Unreached::NotSharing,
            why: "Trunk is not sharing there".into(),
        };

        assert_eq!(
            (
                Folder::refused(unreached),
                Folder::refused(Refused::Lost),
                Folder::refused(Refused::Unavailable)
            ),
            (
                Folder::Unreached {
                    reason: Unreached::NotSharing,
                    why: "Trunk is not sharing there".into()
                },
                Folder::NotConnected,
                Folder::Unavailable
            )
        );
    }
}
