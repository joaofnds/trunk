use serde_json::{Map, Value};
use tauri::ipc::InvokeBody;

use super::Name;

pub(super) const PATH: &str = "path";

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
    /// machine, carrying its path there. `None` when the path names a repository on this
    /// machine.
    #[must_use]
    pub fn of(command: &str, payload: &InvokeBody) -> Option<Self> {
        let InvokeBody::Json(Value::Object(arguments)) = payload else {
            return None;
        };

        let name = Name::parse(arguments.get(PATH)?.as_str()?)?;
        let mut arguments = arguments.clone();
        arguments.insert(PATH.into(), name.path.into());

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
