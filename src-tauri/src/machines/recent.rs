//! The repositories a sharing machine lists as recent, as the viewing machine takes
//! them in: each checked as a path there and named as the window names it.

use serde::Serialize;
use serde_json::Value;

use super::{Answer, Name, Refused, Unreached};

/// What a machine says of the repositories it lists as recent, as the window shows it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Recent {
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
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Repository {
    /// The repository as the window names it, `tailnet://<machine><path>`.
    pub name: String,
    /// Its path on its machine.
    pub path: String,
}

impl Recent {
    /// What `machine` answered when asked for its recent repositories.
    #[must_use]
    pub fn answered(machine: &str, answer: Answer) -> Self {
        let listed = match answer {
            Ok(Value::Array(listed)) => listed,
            Ok(_) => {
                return Self::Failed {
                    why: "it answered with something Trunk does not understand".into(),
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
    pub fn refused(refused: Refused) -> Self {
        match refused {
            Refused::Unavailable => Self::Unavailable,
            Refused::Lost => Self::NotConnected,
            Refused::Unreached { reason, why } => Self::Unreached { reason, why },
        }
    }
}

/// The most recent repositories the window takes from one machine.
const MOST: usize = 1000;

/// The longest path the window takes from a machine, in bytes, the most macOS lets a
/// path have (`PATH_MAX` in `sys/syslimits.h`).
const LONGEST: usize = 1024;

/// `entry` as a repository on `machine`, `None` when it is no path a repository there
/// can have: not absolute, too long, holding a control character, or naming another
/// machine once it follows the machine's name.
fn repository(machine: &str, entry: &Value) -> Option<Repository> {
    let path = entry.as_str()?;
    if !path.starts_with('/') || path.len() > LONGEST || path.chars().any(char::is_control) {
        return None;
    }
    let name = Name { machine, path }.to_string();
    let read = Name::parse(&name)?;
    if read.machine != machine || read.path != path {
        return None;
    }

    Some(Repository {
        name,
        path: path.into(),
    })
}

/// What a machine said when it rejected a question.
fn said(rejected: &Value) -> String {
    rejected
        .as_str()
        .and_then(|written| serde_json::from_str::<Value>(written).ok())
        .and_then(|error| error["message"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "it failed without saying why".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn listed(answer: Value) -> Recent {
        Recent::answered("m5p", Ok(answer))
    }

    fn repository(path: &str) -> Repository {
        Repository {
            name: format!("tailnet://m5p{path}"),
            path: path.into(),
        }
    }

    #[test]
    fn each_recent_repository_there_is_named_on_its_machine_in_its_order() {
        assert_eq!(
            listed(json!(["/Users/ada/trunk", "/Users/ada/atlas"])),
            Recent::Sharing {
                repositories: vec![
                    repository("/Users/ada/trunk"),
                    repository("/Users/ada/atlas")
                ],
                dropped: 0,
            }
        );
    }

    #[test]
    fn a_path_that_would_name_a_repository_on_another_machine_is_dropped() {
        assert_eq!(
            listed(json!(["-rex/Users/x", "/Users/ada/trunk"])),
            Recent::Sharing {
                repositories: vec![repository("/Users/ada/trunk")],
                dropped: 1,
            }
        );
    }

    #[test]
    fn a_path_with_a_control_character_or_too_long_or_not_a_path_is_dropped() {
        let long = format!("/{}", "a".repeat(1024));

        assert_eq!(
            listed(json!(["/a\nb", "/a\u{0}b", long, 7, "relative/x", "/ok"])),
            Recent::Sharing {
                repositories: vec![repository("/ok")],
                dropped: 5,
            }
        );
    }

    #[test]
    fn a_list_past_its_cap_keeps_the_first_and_counts_the_rest_as_dropped() {
        let paths: Vec<String> = (0..1003).map(|n| format!("/r{n}")).collect();

        let Recent::Sharing {
            repositories,
            dropped,
        } = listed(json!(paths))
        else {
            panic!("a list is sharing");
        };

        assert_eq!(
            (
                repositories.len(),
                repositories.last().map(|r| r.path.as_str()),
                dropped
            ),
            (1000, Some("/r999"), 3)
        );
    }

    #[test]
    fn an_answer_that_is_no_list_is_not_understood() {
        assert_eq!(
            listed(json!({ "paths": [] })),
            Recent::Failed {
                why: "it answered with something Trunk does not understand".into()
            }
        );
    }

    #[test]
    fn a_rejected_question_says_what_the_machine_said() {
        let rejected = Value::String(
            trunk_git::error::TrunkError::new(
                "unknown_command",
                "Unknown command: recent_repositories",
            )
            .to_json(),
        );

        assert_eq!(
            Recent::answered("m5p", Err(rejected)),
            Recent::Failed {
                why: "Unknown command: recent_repositories".into()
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
            Recent::refused(unreached),
            Recent::Unreached {
                reason: Unreached::NotSharing,
                why: "Trunk is not sharing there".into()
            }
        );
        assert_eq!(Recent::refused(Refused::Lost), Recent::NotConnected);
        assert_eq!(Recent::refused(Refused::Unavailable), Recent::Unavailable);
    }
}
