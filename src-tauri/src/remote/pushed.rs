use std::process::Output;

use serde::Serialize;
use ts_rs::TS;

/// What a push that git carried out sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Pushed {
    Something,
    Nothing,
}

impl Pushed {
    /// Git says "Everything up-to-date" for each address of the remote that lacked
    /// nothing, and names each one it sent something to.
    pub(super) fn read(git: &Output) -> Self {
        let said = String::from_utf8_lossy(&git.stderr);
        let had_everything = said.lines().any(|line| line == "Everything up-to-date");
        let sent = said.lines().any(|line| line.starts_with("To "));

        if had_everything && !sent {
            Self::Nothing
        } else {
            Self::Something
        }
    }
}
