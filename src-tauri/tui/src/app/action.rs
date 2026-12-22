//! What a key asks of the app, and what the app asks of the loop in turn.

use super::Motion;
use crate::detail::RepoPath;
use crate::staging::Staging;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Moves the focused pane's selection.
    Move(Motion),
    HalfPageUp,
    HalfPageDown,
    /// Focuses the next shown pane to the right, wrapping round.
    NextPane,
    /// Focuses the next shown pane to the left, wrapping round.
    PreviousPane,
    /// Focuses the shown pane to the left, staying put at the leftmost.
    FocusLeft,
    /// Focuses the shown pane to the right, staying put at the rightmost.
    FocusRight,
    ToggleSidebar,
    ToggleDetail,
    Open,
    /// Selects the next of the detail's files, whose diff follows when it is open.
    NextFile,
    /// Selects the previous of the detail's files, whose diff follows when it is open.
    PreviousFile,
    /// Scrolls the diff to the next hunk's header.
    NextHunk,
    /// Scrolls the diff to the header of the hunk it is in, or else the one before.
    PreviousHunk,
    /// Backs out one level: closes the diff, else leaves the files or the sidebar for
    /// the centre pane.
    Back,
    /// Backs out as [`Action::Back`] does, and quits from the graph.
    Close,
    /// Asks to open the selected file in the editor.
    Edit,
    /// Asks to stage the selected file, when it is listed among the unstaged files.
    Stage,
    /// Asks to unstage the selected file, when it is listed among the staged files.
    Unstage,
    /// Asks to read the repository again.
    Refresh,
    /// Lists every key until the next key.
    Help,
    /// Opens the prompt for a search of the graph.
    Find,
    /// Types a character into the open prompt.
    Type(char),
    /// Erases the last character of the open prompt, closing it when there is none.
    Erase,
    /// Selects the next row the last search finds, below the selection.
    NextMatch,
    /// Selects the next row the last search finds, above the selection.
    PreviousMatch,
    Quit,
}

/// What the loop does for the reader before it takes their next key, as it needs the
/// terminal or the repository and would change what the next key acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Edit(Edit),
    Staging(Staging),
    Refresh,
}

/// A file of the working tree to open in the editor, by its path from the root, at a
/// line of it when one is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub path: RepoPath,
    pub line: Option<u32>,
}
