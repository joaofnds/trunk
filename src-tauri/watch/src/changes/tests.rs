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
