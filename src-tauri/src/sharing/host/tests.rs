use super::*;
use crate::sharing::folders::Named;

#[test]
fn the_listeners_files_are_kept_in_the_data_folder_given() {
    let home = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let folders = Folders::try_from(Named {
        home: home.path().to_owned(),
        data: data.path().to_owned(),
    })
    .unwrap();

    let shared = places(
        crate::app_identity::RELEASED,
        home.path().join("trunk"),
        &folders,
    );

    assert_eq!(
        (
            shared.data,
            shared.last_exit,
            shared.refusals,
            shared.secret
        ),
        (
            data.path().to_owned(),
            crate::serve::last_exit::within(data.path()),
            crate::serve::refusals::within(data.path()),
            crate::serve::secret::within(data.path()),
        )
    );
}

#[test]
fn another_system_shares_nothing_and_needs_no_home_or_program_to_say_so() {
    let host = host(
        &Build {
            identifier: crate::app_identity::RELEASED,
            macos: false,
        },
        || Err(TrunkError::new(Code::NoHome, "no folders")),
        || Err(std::io::Error::other("no program")),
    );

    assert!(matches!(host, Ok(Host::OtherSystem)), "{host:?}");
}

#[test]
fn a_mac_whose_folders_cannot_be_told_says_why() {
    let host = host(
        &Build {
            identifier: crate::app_identity::RELEASED,
            macos: true,
        },
        || Err(TrunkError::new(Code::NoHome, "no home")),
        || Ok("/Applications/Trunk.app/Contents/MacOS/trunk".into()),
    );

    assert_eq!(host.unwrap_err().message, "no home");
}
