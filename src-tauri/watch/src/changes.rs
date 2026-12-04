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
    pub fn of(event: notify::Result<Event>) -> Option<Self> {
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
mod tests {
    use std::path::PathBuf;

    use notify::event::{AccessKind, AccessMode, CreateKind, Flag, ModifyKind, RemoveKind};
    use notify::{Event, EventKind};

    use super::{Changes, Paths};

    fn paths(names: &[&str]) -> Changes {
        Changes::Paths(Paths::of(names.iter().map(PathBuf::from)).unwrap())
    }

    #[test]
    fn no_paths_make_no_set_of_changed_paths() {
        assert_eq!(Paths::of(Vec::new()), None);
    }

    #[test]
    fn an_event_names_the_paths_it_changed() {
        let event = Event::new(EventKind::Modify(ModifyKind::Any))
            .add_path("/repo/a".into())
            .add_path("/repo/b".into());

        assert_eq!(Changes::of(Ok(event)), Some(paths(&["/repo/a", "/repo/b"])));
    }

    #[test]
    fn an_event_without_paths_is_no_change() {
        let event = Event::new(EventKind::Modify(ModifyKind::Any));

        assert_eq!(Changes::of(Ok(event)), None);
    }

    #[test]
    fn a_rescan_is_an_unscoped_change() {
        let event = Event::new(EventKind::Any)
            .add_path("/repo/a".into())
            .set_flag(Flag::Rescan);

        assert_eq!(Changes::of(Ok(event)), Some(Changes::Unscoped));
    }

    #[test]
    fn a_rescan_naming_no_path_is_an_unscoped_change() {
        let event = Event::new(EventKind::Any).set_flag(Flag::Rescan);

        assert_eq!(Changes::of(Ok(event)), Some(Changes::Unscoped));
    }

    #[test]
    fn a_rescan_on_a_read_is_an_unscoped_change() {
        let event = Event::new(EventKind::Access(AccessKind::Open(AccessMode::Any)))
            .add_path("/repo/a".into())
            .set_flag(Flag::Rescan);

        assert_eq!(Changes::of(Ok(event)), Some(Changes::Unscoped));
    }

    #[test]
    fn a_backend_error_is_an_unscoped_change() {
        let error = notify::Error::generic("events were lost");

        assert_eq!(Changes::of(Err(error)), Some(Changes::Unscoped));
    }

    macro_rules! a_read {
        ($($name:ident: $access:expr,)*) => {$(
            #[test]
            fn $name() {
                let event = Event::new(EventKind::Access($access)).add_path("/repo/a".into());

                assert_eq!(Changes::of(Ok(event)), None);
            }
        )*};
    }

    a_read! {
        opening_a_file_is_no_change: AccessKind::Open(AccessMode::Any),
        reading_a_file_is_no_change: AccessKind::Read,
        closing_a_read_handle_is_no_change: AccessKind::Close(AccessMode::Read),
    }

    macro_rules! a_write {
        ($($name:ident: $kind:expr,)*) => {$(
            #[test]
            fn $name() {
                let event = Event::new($kind).add_path("/repo/a".into());

                assert_eq!(Changes::of(Ok(event)), Some(paths(&["/repo/a"])));
            }
        )*};
    }

    a_write! {
        closing_a_write_handle_changes_its_path:
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
        creating_a_file_changes_its_path: EventKind::Create(CreateKind::File),
        modifying_a_file_changes_its_path: EventKind::Modify(ModifyKind::Any),
        removing_a_file_changes_its_path: EventKind::Remove(RemoveKind::File),
        an_unknown_event_changes_its_path: EventKind::Any,
    }
}
