use trunk_git::git_path::GitPath;

use super::Motion;
use crate::staging::Staging;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Move(Motion),
    HalfPageUp,
    HalfPageDown,
    NextPane,
    PreviousPane,
    FocusLeft,
    FocusRight,
    ToggleSidebar,
    ToggleDetail,
    Open,
    NextFile,
    PreviousFile,
    NextHunk,
    PreviousHunk,
    Back,
    Close,
    Edit,
    Stage,
    Unstage,
    Refresh,
    Help,
    Find,
    Type(char),
    Erase,
    NextMatch,
    PreviousMatch,
    Quit,
}

/// Needs the terminal or the repository and would change what the next key acts on, so
/// the loop does it before it takes that key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Edit(Edit),
    Staging(Staging),
    Refresh,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub path: GitPath,
    pub line: Option<u32>,
}
