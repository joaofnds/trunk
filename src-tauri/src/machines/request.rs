use serde_json::{Map, Value};
use tauri::ipc::InvokeBody;

use super::Name;

pub(super) const PATH: &str = "path";

/// Every argument of a repository command that names a repository, as the window
/// writes it. A redo names the one its undo ran in beside the one it acts on.
pub const REPOSITORY_ARGUMENTS: [&str; 2] = [PATH, "expectedRepoPath"];

pub(super) const OPENS: &str = "open_repo";

pub(super) const HIDES: &str = "set_ref_visibility";

pub(super) const CLOSES: [&str; 2] = ["close_repo", "force_close_repo"];

#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    pub(super) machine: String,
    pub(super) command: String,
    pub(super) arguments: Map<String, Value>,
}

impl Request {
    /// The request `command` makes when its path names a repository on another
    /// machine, with each argument that names that repository carrying its path
    /// there. `None` when the path names a repository on this machine.
    #[must_use]
    pub fn of(command: &str, payload: &InvokeBody) -> Option<Self> {
        let InvokeBody::Json(Value::Object(arguments)) = payload else {
            return None;
        };

        let named = arguments.get(PATH)?.as_str()?;
        let name = Name::parse(named)?;
        let mut arguments = arguments.clone();
        for argument in REPOSITORY_ARGUMENTS {
            if arguments.get(argument).and_then(Value::as_str) == Some(named) {
                arguments.insert(argument.into(), name.path.into());
            }
        }

        Some(Self {
            machine: name.machine.into(),
            command: command.into(),
            arguments,
        })
    }

    pub(super) fn path(&self) -> &str {
        self.arguments[PATH]
            .as_str()
            .expect("a request is made with its path")
    }
    pub(super) fn closes(&self) -> bool {
        CLOSES.contains(&self.command.as_str())
    }
}

#[cfg(test)]
mod tests;
