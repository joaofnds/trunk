use std::path::Path;

use super::*;
use crate::sharing::agent::Job;
use crate::sharing::folders::{Folders, Named};
use crate::sharing::host::places;

fn installed(home: &Path) -> Places {
    let program = home.join("Applications/Trunk.app/Contents/MacOS/trunk");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, "").unwrap();
    std::fs::create_dir_all(agent::plist_path(home).parent().unwrap()).unwrap();

    let folders = Folders::try_from(Named {
        home: home.to_owned(),
        data: home.join("data"),
    })
    .unwrap();

    places(crate::app_identity::RELEASED, program, &folders)
}

fn plist_running(program: &Path, places: &Places) -> Vec<u8> {
    let job = Job {
        program,
        ..places.job()
    };

    job.plist()
}

#[test]
fn a_plist_naming_a_program_that_is_gone_is_pointed_at_this_trunk() {
    let home = tempfile::tempdir().unwrap();
    let places = installed(home.path());
    let gone = home.path().join("Old.app/Contents/MacOS/trunk");
    std::fs::write(&places.plist, plist_running(&gone, &places)).unwrap();

    assert!(repair(&places).unwrap());

    let written = std::fs::read(&places.plist).unwrap();
    assert_eq!(agent::program_of(&written), Some(places.program));
}

#[test]
fn a_plist_naming_a_program_still_there_is_left_alone() {
    let home = tempfile::tempdir().unwrap();
    let places = installed(home.path());
    let other = home.path().join("Other.app/Contents/MacOS/trunk");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&other, "").unwrap();
    std::fs::write(&places.plist, plist_running(&other, &places)).unwrap();

    assert!(!repair(&places).unwrap());

    let written = std::fs::read(&places.plist).unwrap();
    assert_eq!(agent::program_of(&written), Some(other));
}

#[test]
fn no_plist_is_written_where_sharing_was_never_on() {
    let home = tempfile::tempdir().unwrap();
    let places = installed(home.path());

    assert!(!repair(&places).unwrap());
    assert!(!places.plist.exists());
}

#[test]
fn a_trunk_that_may_not_share_rewrites_no_plist() {
    let home = tempfile::tempdir().unwrap();
    let mut places = installed(home.path());
    places.cannot_share = Some("Trunk is not installed in Applications".into());
    let gone = home.path().join("Old.app/Contents/MacOS/trunk");
    std::fs::write(&places.plist, plist_running(&gone, &places)).unwrap();

    assert!(!repair(&places).unwrap());

    let written = std::fs::read(&places.plist).unwrap();
    assert_eq!(agent::program_of(&written), Some(gone));
}

#[test]
fn a_plist_that_will_not_read_is_reported() {
    let home = tempfile::tempdir().unwrap();
    let places = installed(home.path());
    std::fs::create_dir(&places.plist).unwrap();

    assert!(repair(&places).is_err());
}
