//! Which work may start in each phase of an update, and how much of it is running.

use super::UpdatePermit;

/// The commands that write what is not saved yet, which the window still sends while an
/// update waits to be installed.
const FLUSHES: [&str; 6] = [
    "prefs_get",
    "prefs_set",
    "prefs_set_tabs",
    "save_draft",
    "get_draft",
    "delete_draft",
];

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Open,
    /// Nothing new starts, and the work already running has not settled.
    Draining(UpdatePermit),
    /// Everything settled, and the window writes what it has not saved.
    Preparing(UpdatePermit),
    Installing(UpdatePermit),
    Exiting,
}

#[derive(Debug)]
pub(super) enum Request<'a> {
    /// Work Trunk starts on its own.
    OwnWork,
    Command {
        name: &'a str,
        permit: Option<UpdatePermit>,
    },
    /// A setting picked from the native menu.
    MenuSave,
}

impl Request<'_> {
    pub(super) fn save(&self) -> Option<Save> {
        match self {
            Self::Command { name, .. } if *name == "prefs_set_tabs" => Some(Save::Tabs),
            Self::MenuSave => Some(Save::Menu),
            Self::OwnWork | Self::Command { .. } => None,
        }
    }
}

/// A settings write a quit waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Save {
    Tabs,
    Menu,
}

#[derive(Debug, Default)]
pub(super) struct Admission {
    pub(super) phase: Phase,
    active: usize,
    tab_saves: usize,
    menu_saves: usize,
    preparations: u64,
    #[cfg(any(test, feature = "test-util"))]
    pub(super) parked: usize,
}

impl Admission {
    pub(super) fn admits(&self, request: &Request<'_>) -> bool {
        match (&self.phase, request) {
            (Phase::Open, _) => true,
            (
                Phase::Preparing(current),
                Request::Command {
                    name,
                    permit: Some(permit),
                },
            ) => permit == current && FLUSHES.contains(name),
            _ => false,
        }
    }

    pub(super) const fn enter(&mut self, save: Option<Save>) {
        self.active += 1;
        match save {
            Some(Save::Tabs) => self.tab_saves += 1,
            Some(Save::Menu) => self.menu_saves += 1,
            None => {}
        }
    }

    pub(super) fn leave(&mut self, save: Option<Save>) {
        self.active -= 1;
        match save {
            Some(Save::Tabs) => self.tab_saves -= 1,
            Some(Save::Menu) => self.menu_saves -= 1,
            None => {}
        }

        self.settle_drain();
    }

    /// Turns a drain into preparation once nothing admitted before it still runs.
    pub(super) fn settle_drain(&mut self) {
        if self.is_active() {
            return;
        }

        if let Phase::Draining(permit) = &self.phase {
            self.phase = Phase::Preparing(permit.clone());
        }
    }

    pub(super) fn next_permit(&mut self) -> UpdatePermit {
        self.preparations += 1;

        UpdatePermit::numbered(self.preparations)
    }

    pub(super) const fn is_active(&self) -> bool {
        self.active != 0
    }

    pub(super) const fn is_saving(&self) -> bool {
        self.tab_saves != 0 || self.menu_saves != 0
    }

    pub(super) const fn is_saving_tabs(&self) -> bool {
        self.tab_saves != 0
    }
}
