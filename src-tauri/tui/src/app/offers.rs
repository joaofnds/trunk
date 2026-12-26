use crate::detail::{Changeset, Group};
use crate::staging::{Part, Staging};

use super::{Action, App, Edit, Focus, Job};

impl App {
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
            Changeset::Uncommitted(Group::Unstaged) => Some(Staging::Stage(part)),
            Changeset::Uncommitted(Group::Staged) => Some(Staging::Unstage(part)),
            Changeset::Commit(_) | Changeset::Uncommitted(Group::Conflicted) => None,
        }
    }

    pub(super) fn staging_asked(&self, action: Action) -> Option<Job> {
        let staging = self.staging_offered()?;
        let offered = match staging {
            Staging::Stage(_) => Action::Stage,
            Staging::Unstage(_) => Action::Unstage,
        };

        (offered == action).then_some(Job::Staging(staging))
    }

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
