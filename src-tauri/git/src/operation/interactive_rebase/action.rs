use serde::Deserialize;
use ts_rs::TS;

use crate::commit_id::CommitId;

#[derive(Debug, Deserialize, Clone, TS)]
#[serde(rename_all = "camelCase")]
pub struct RebaseTodoAction {
    pub oid: CommitId,
    pub action: RebaseAction,
    pub new_message: Option<String>,
}

/// The todo commands the editor offers. Anything else, `exec` above all, is refused when
/// the request is parsed, because git runs whatever command the todo names.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum RebaseAction {
    Pick,
    Reword,
    Squash,
    Drop,
}

impl RebaseTodoAction {
    pub(super) fn todo_line(&self) -> String {
        format!("{} {}\n", self.action.keyword(), self.oid)
    }
}

impl RebaseAction {
    const fn keyword(self) -> &'static str {
        match self {
            Self::Pick => "pick",
            Self::Reword => "reword",
            Self::Squash => "squash",
            Self::Drop => "drop",
        }
    }
}

#[cfg(test)]
mod tests;
