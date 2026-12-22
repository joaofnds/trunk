//! Sharing, the setting that lets the user's other machines open this Mac's
//! repositories.
//!
//! Turned on, a listener answers them over the tailnet with no Trunk window open
//! here (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

use std::path::PathBuf;

pub mod agent;
pub mod mac;
pub mod state;

use trunk_git::environment::Environment;

use state::{Host, Places};

/// The folders sharing keeps its files in, both absolute, since the plist hands the
/// data folder to a listener launchd starts in another working folder than Trunk's.
#[derive(Debug)]
pub struct Folders {
    /// This account's home, which holds the launch agent.
    home: PathBuf,
    /// The folder the released Trunk keeps its data in, which holds the listener's files.
    data: PathBuf,
}

impl Folders {
    /// Sharing's folders: the account's `home` and the released Trunk's `data`.
    ///
    /// # Errors
    ///
    /// Returns why, in words a user is shown, when a folder is not absolute.
    pub fn new(home: PathBuf, data: PathBuf) -> Result<Self, String> {
        if !home.is_absolute() {
            return Err(NO_HOME.to_owned());
        }
        if !data.is_absolute() {
            return Err(NO_DATA.to_owned());
        }

        Ok(Self { home, data })
    }
}

/// The folders `environment` names.
///
/// # Errors
///
/// Returns why, in words a user is shown, when `HOME` or the data folder names no
/// absolute folder.
pub fn folders(environment: &Environment) -> Result<Folders, String> {
    let home = environment.path("HOME").ok_or_else(|| NO_HOME.to_owned())?;
    let data = trunk_review::reviewdb::data_dir_for(crate::app_identity::RELEASED, environment)
        .map_err(|error| error.message)?;

    Folders::new(home, data)
}

const NO_HOME: &str =
    "Trunk cannot tell this account's home folder, as HOME names no absolute folder";

const NO_DATA: &str =
    "Trunk cannot tell its data folder, as TRUNK_DATA_DIR names no absolute folder";

/// What the Trunk built under `identifier` shares from.
///
/// A Mac (`macos`) keeps sharing's files in its `folders`, beside this Trunk's
/// `program`. Another system, where sharing is not built, asks for neither.
///
/// # Errors
///
/// Returns why, in words a user is shown, when a Mac's folders or this Trunk's
/// program cannot be told.
pub fn host(
    identifier: &str,
    macos: bool,
    folders: impl FnOnce() -> Result<Folders, String>,
    program: impl FnOnce() -> std::io::Result<PathBuf>,
) -> Result<Host, String> {
    if !macos {
        return Ok(Host::OtherSystem);
    }
    let program =
        program().map_err(|error| format!("Trunk cannot tell where it runs from: {error}"))?;
    let folders = folders()?;

    Ok(Host::Mac(places(identifier, program, &folders)))
}

/// Where the Trunk built under `identifier`, running as `program`, keeps sharing's
/// files in `folders`, and whether it may share.
#[must_use]
pub fn places(identifier: &str, program: PathBuf, folders: &Folders) -> Places {
    Places {
        plist: agent::plist_path(&folders.home),
        data: folders.data.clone(),
        last_exit: crate::serve::last_exit::within(&folders.data),
        refusals: crate::serve::refusals::within(&folders.data),
        secret: crate::serve::secret::within(&folders.data),
        cannot_share: agent::installed(&program, &folders.home, identifier).err(),
        program,
    }
}

/// Point a plist whose program no longer exists at `places.program`.
///
/// So a listener whose app was moved or renamed starts at the next login. A plist
/// whose program is still there is left as it is, and so is every plist when this
/// Trunk may not share. Returns whether it rewrote the plist.
///
/// # Errors
///
/// Returns why when the plist cannot be rewritten.
pub fn repair(places: &Places) -> std::io::Result<bool> {
    if places.cannot_share.is_some() {
        return Ok(false);
    }
    let Ok(written) = std::fs::read(&places.plist) else {
        return Ok(false);
    };
    let Some(named) = agent::program_of(&written) else {
        return Ok(false);
    };
    if named.exists() || named == places.program {
        return Ok(false);
    }

    std::fs::write(&places.plist, agent::written(&places.program, &places.data))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn installed(home: &Path) -> Places {
        let program = home.join("Applications/Trunk.app/Contents/MacOS/trunk");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "").unwrap();
        std::fs::create_dir_all(agent::plist_path(home).parent().unwrap()).unwrap();

        let folders = Folders::new(home.to_owned(), home.join("data")).unwrap();

        places(crate::app_identity::RELEASED, program, &folders)
    }

    #[test]
    fn the_listeners_files_are_kept_in_the_data_folder_given() {
        let home = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let folders = Folders::new(home.path().to_owned(), data.path().to_owned()).unwrap();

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

    macro_rules! refused {
        ($($name:ident: $home:expr, $data:expr => $why:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let refusal = Folders::new($home.into(), $data.into()).unwrap_err();

                    assert_eq!(refusal, $why);
                }
            )*
        };
    }

    refused! {
        an_empty_home_is_refused: "", "/data" => NO_HOME;
        a_relative_home_is_refused: "home", "/data" => NO_HOME;
        an_empty_data_folder_is_refused: "/home", "" => NO_DATA;
        a_relative_data_folder_is_refused: "/home", "data" => NO_DATA;
    }

    #[test]
    fn another_system_shares_nothing_and_needs_no_home_or_program_to_say_so() {
        let host = host(
            crate::app_identity::RELEASED,
            false,
            || Err("no folders".to_owned()),
            || Err(std::io::Error::other("no program")),
        );

        assert!(matches!(host, Ok(Host::OtherSystem)), "{host:?}");
    }

    #[test]
    fn a_mac_whose_folders_cannot_be_told_says_why() {
        let host = host(
            crate::app_identity::RELEASED,
            true,
            || Err(NO_HOME.to_owned()),
            || Ok("/Applications/Trunk.app/Contents/MacOS/trunk".into()),
        );

        assert_eq!(host.unwrap_err(), NO_HOME);
    }

    #[test]
    fn a_plist_naming_a_program_that_is_gone_is_pointed_at_this_trunk() {
        let home = tempfile::tempdir().unwrap();
        let places = installed(home.path());
        let gone = home.path().join("Old.app/Contents/MacOS/trunk");
        std::fs::write(&places.plist, agent::written(&gone, &places.data)).unwrap();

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
        std::fs::write(&places.plist, agent::written(&other, &places.data)).unwrap();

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
        std::fs::write(&places.plist, agent::written(&gone, &places.data)).unwrap();

        assert!(!repair(&places).unwrap());

        let written = std::fs::read(&places.plist).unwrap();
        assert_eq!(agent::program_of(&written), Some(gone));
    }
}
