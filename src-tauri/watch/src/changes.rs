//! What the changes a watch's file system reports say changed on disk.

use std::collections::{BTreeSet, btree_set};
use std::path::PathBuf;

use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind};

/// What changed on disk.
#[derive(Debug, PartialEq, Eq)]
pub enum Changes {
    /// The paths the file system named.
    Paths(Paths),
    /// The file system lost track of what changed, so every view refreshes.
    Unscoped,
}

impl Changes {
    /// What `event` says changed, or `None` when it changed nothing: it names no
    /// path, or it only read a file.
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

/// The paths a change named: at least one, and each once.
#[derive(Debug, PartialEq, Eq)]
pub struct Paths(BTreeSet<PathBuf>);

impl Paths {
    /// `paths`, or `None` when there are none.
    #[must_use]
    pub fn of(paths: impl IntoIterator<Item = PathBuf>) -> Option<Self> {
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

/// An access that left the file as it was: anything but closing a handle opened
/// for writing.
fn is_a_read(kind: EventKind) -> bool {
    matches!(kind, EventKind::Access(access) if access != AccessKind::Close(AccessMode::Write))
}

#[cfg(test)]
mod tests;
