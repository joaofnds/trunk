//! Sharing, the setting that lets the user's other machines open this Mac's
//! repositories.
//!
//! Turned on, a listener answers them over the tailnet with no Trunk window open
//! here (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

use std::path::PathBuf;

pub mod agent;
pub mod mac;
pub mod state;

use state::{Host, Places};

/// The folders sharing keeps its files in.
#[derive(Debug, Clone)]
pub struct Folders {
    /// This account's home, which holds the launch agent.
    pub home: PathBuf,
    /// The folder the released Trunk keeps its data in, which holds the listener's files.
    pub data: PathBuf,
}

/// The folders this process's environment names, or `None` when `HOME` names no home,
/// so no file of sharing's is written relative to wherever Trunk runs.
#[must_use]
pub fn folders() -> Option<Folders> {
    let home = std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)?;

    Some(Folders {
        home,
        data: trunk_review::reviewdb::data_dir_for(crate::app_identity::RELEASED),
    })
}

/// What the Trunk built under `identifier` shares from.
///
/// A Mac (`macos`) keeps sharing's files in its `folders`, beside this Trunk's
/// `program`. Another system, where sharing is not built, asks for neither.
///
/// # Errors
///
/// Returns why, in words a user is shown, when a Mac's home or this Trunk's program
/// cannot be told.
pub fn host(
    identifier: &str,
    macos: bool,
    folders: impl FnOnce() -> Option<Folders>,
    program: impl FnOnce() -> std::io::Result<PathBuf>,
) -> Result<Host, String> {
    if !macos {
        return Ok(Host::OtherSystem);
    }
    let program =
        program().map_err(|error| format!("Trunk cannot tell where it runs from: {error}"))?;
    let folders = folders().ok_or_else(|| {
        "Trunk cannot tell this account's home folder, as HOME is not set".to_owned()
    })?;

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

        let folders = Folders {
            home: home.to_owned(),
            data: home.join("data"),
        };

        places(crate::app_identity::RELEASED, program, &folders)
    }

    #[test]
    fn the_listeners_files_are_kept_in_the_data_folder_given() {
        let home = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let folders = Folders {
            home: home.path().to_owned(),
            data: data.path().to_owned(),
        };

        let shared = places(
            crate::app_identity::RELEASED,
            home.path().join("trunk"),
            &folders,
        );

        let elsewhere: Vec<&PathBuf> = [&shared.data, &shared.last_exit, &shared.secret]
            .into_iter()
            .filter(|place| !place.starts_with(data.path()))
            .collect();
        assert_eq!(elsewhere, Vec::<&PathBuf>::new());
    }

    #[test]
    fn another_system_shares_nothing_and_needs_no_home_or_program_to_say_so() {
        let host = host(
            crate::app_identity::RELEASED,
            false,
            || None,
            || Err(std::io::Error::other("no program")),
        );

        assert!(matches!(host, Ok(Host::OtherSystem)), "{host:?}");
    }

    #[test]
    fn a_mac_whose_home_cannot_be_told_says_so() {
        let host = host(
            crate::app_identity::RELEASED,
            true,
            || None,
            || Ok("/Applications/Trunk.app/Contents/MacOS/trunk".into()),
        );

        assert_eq!(
            host.unwrap_err(),
            "Trunk cannot tell this account's home folder, as HOME is not set"
        );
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
