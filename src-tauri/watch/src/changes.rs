use std::collections::{BTreeSet, btree_set};
use std::path::PathBuf;

use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Changes {
    Paths(Paths),
    Unscoped,
}

impl Changes {
    #[must_use]
    pub(crate) fn of(event: notify::Result<Event>) -> Option<Self> {
        let Ok(event) = event else {
            return Some(Self::Unscoped);
        };

        if event.need_rescan() {
            return Some(Self::Unscoped);
        }

        if is_a_read(event.kind) {
            return None;
        }

        Paths::of(event.paths).map(Self::Paths)
    }

    pub(crate) fn absorb(&mut self, more: Self) {
        match (self, more) {
            (Self::Unscoped, _) => {}
            (held, Self::Unscoped) => *held = Self::Unscoped,
            (Self::Paths(held), Self::Paths(more)) => held.0.extend(more.0),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Paths(BTreeSet<PathBuf>);

impl Paths {
    #[must_use]
    pub(crate) fn of(paths: impl IntoIterator<Item = PathBuf>) -> Option<Self> {
        let paths: BTreeSet<PathBuf> = paths.into_iter().collect();

        if paths.is_empty() {
            return None;
        }

        Some(Self(paths))
    }
}

impl IntoIterator for Paths {
    type Item = PathBuf;
    type IntoIter = btree_set::IntoIter<PathBuf>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

fn is_a_read(kind: EventKind) -> bool {
    matches!(kind, EventKind::Access(access) if access != AccessKind::Close(AccessMode::Write))
}

#[cfg(test)]
mod tests;
