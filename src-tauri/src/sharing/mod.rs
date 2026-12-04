//! Sharing, the setting that lets the user's other machines open this Mac's
//! repositories.
//!
//! Turned on, a listener answers them over the tailnet with no Trunk window open
//! here (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

use std::path::{Path, PathBuf};

pub mod agent;
pub mod mac;
pub mod state;

use state::{Host, Places};

/// This account's home folder, or `None` when `HOME` names none, so no file of
/// sharing's is written relative to wherever Trunk runs.
#[must_use]
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

/// What the Trunk built under `identifier` shares from.
///
/// A Mac (`macos`) keeps sharing's files under the account's `home`, beside this
/// Trunk's `program`. Another system, where sharing is not built, asks for neither.
///
/// # Errors
///
/// Returns why, in words a user is shown, when a Mac's home or this Trunk's program
/// cannot be told.
pub fn host(
    identifier: &str,
    macos: bool,
    home: impl FnOnce() -> Option<PathBuf>,
    program: impl FnOnce() -> std::io::Result<PathBuf>,
) -> Result<Host, String> {
    if !macos {
        return Ok(Host::OtherSystem);
    }
    let program =
        program().map_err(|error| format!("Trunk cannot tell where it runs from: {error}"))?;
    let home = home().ok_or_else(|| {
        "Trunk cannot tell this account's home folder, as HOME is not set".to_owned()
    })?;

    Ok(Host::Mac(places(identifier, program, &home)))
}

/// Where the Trunk built under `identifier`, running as `program` for the account
/// whose home is `home`, keeps sharing's files, and whether it may share.
#[must_use]
pub fn places(identifier: &str, program: PathBuf, home: &Path) -> Places {
    Places {
        plist: agent::plist_path(home),
        data: trunk_review::reviewdb::data_dir_for(crate::app_identity::RELEASED),
        last_exit: crate::serve::last_exit::path(),
        secret: crate::serve::secret::path(),
        cannot_share: agent::installed(&program, home, identifier).err(),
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

    fn installed(home: &Path) -> Places {
        let program = home.join("Applications/Trunk.app/Contents/MacOS/trunk");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "").unwrap();
        std::fs::create_dir_all(agent::plist_path(home).parent().unwrap()).unwrap();

        places(crate::app_identity::RELEASED, program, home)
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
