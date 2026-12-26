use super::UpdatePermit;

pub(crate) const SAVES_TABS: &str = "prefs_set_tabs";

pub(crate) const FLUSHES: [&str; 6] = [
    "prefs_get",
    "prefs_set",
    SAVES_TABS,
    "save_draft",
    "get_draft",
    "delete_draft",
];

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Open,
    Draining(UpdatePermit),
    Preparing(UpdatePermit),
    Installing(UpdatePermit),
    Exiting,
}

#[derive(Debug)]
pub(super) enum Request<'a> {
    OwnWork,
    Command {
        name: &'a str,
        permit: Option<UpdatePermit>,
    },
    MenuSave,
}

impl Request<'_> {
    pub(super) fn save(&self) -> Option<Save> {
        match self {
            Self::Command { name, .. } if *name == SAVES_TABS => Some(Save::Tabs),
            Self::MenuSave => Some(Save::Menu),
            Self::OwnWork | Self::Command { .. } => None,
        }
    }
}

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
    #[cfg(test)]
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
