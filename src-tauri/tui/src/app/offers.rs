//! What the file or the hunk the reader is on can be asked to do.

use crate::detail::Changeset;
use crate::staging::{Part, Staging};

use super::{Action, App, Edit, Focus, Job};

impl App {
    /// What staging offers where the focus is: the selected file while the files have it,
    /// the hunk under the cursor while the diff has it. A commit's file or a conflicted
    /// one is offered nothing.
    #[must_use]
    pub fn staging_offered(&self) -> Option<Staging> {
        let listed = self.detail.selected()?;
        let path = listed.file.path.clone();
        let part = match self.panes.focus() {
            Focus::Detail => Part::File(path),
            Focus::Diff => Part::Hunk(path, self.open_diff()?.hunk_at(self.diff.row())?.clone()),
            Focus::Sidebar | Focus::Graph => return None,
        };

        match listed.changeset {
            Changeset::Unstaged => Some(Staging::Stage(part)),
            Changeset::Staged => Some(Staging::Unstage(part)),
            Changeset::Commit(_) | Changeset::Conflicted => None,
        }
    }

    /// The staging `action` asks for, when it is the one offered.
    pub(super) fn staging_asked(&self, action: Action) -> Option<Job> {
        let staging = self.staging_offered()?;
        let offered = match staging {
            Staging::Stage(_) => Action::Stage,
            Staging::Unstage(_) => Action::Unstage,
        };

        (offered == action).then_some(Job::Staging(staging))
    }

    /// The selected file to open in the editor, at the line under the diff's cursor when
    /// the diff is open, while the files or the diff have the focus.
    pub(super) fn edit(&self) -> Option<Edit> {
        match self.panes.focus() {
            Focus::Detail | Focus::Diff => self.detail.selected().map(|listed| Edit {
                path: listed.file.path.clone(),
                line: self
                    .open_diff()
                    .and_then(|diff| diff.new_line_at(self.diff.row())),
            }),
            Focus::Sidebar | Focus::Graph => None,
        }
    }
}
