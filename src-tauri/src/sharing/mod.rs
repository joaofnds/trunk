//! Sharing, the setting that lets the user's other machines open this Mac's
//! repositories.
//!
//! Turned on, a listener answers them over the tailnet with no Trunk window open
//! here (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

use std::path::{Path, PathBuf};

pub mod agent;
pub mod mac;
pub mod state;

use state::Places;

/// This account's home folder, or `None` when `HOME` names none, so no file of
/// sharing's is written relative to wherever Trunk runs.
#[must_use]
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

/// Where the Trunk built under `identifier`, running as `program` for the account
/// whose home is `home`, keeps sharing's files, and whether it may share.
#[must_use]
pub fn places(identifier: &str, program: PathBuf, home: &Path) -> Places {
    Places {
        plist: agent::plist_path(home),
        last_exit: crate::serve::last_exit::path(),
        secret: crate::serve::secret::path(),
        cannot_share: agent::installed(&program, home, identifier).err(),
        program,
        macos: cfg!(target_os = "macos"),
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

    std::fs::write(&places.plist, agent::written(&places.program))?;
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
    fn a_plist_naming_a_program_that_is_gone_is_pointed_at_this_trunk() {
        let home = tempfile::tempdir().unwrap();
        let places = installed(home.path());
        let gone = home.path().join("Old.app/Contents/MacOS/trunk");
        std::fs::write(&places.plist, agent::written(&gone)).unwrap();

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
        std::fs::write(&places.plist, agent::written(&other)).unwrap();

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
        std::fs::write(&places.plist, agent::written(&gone)).unwrap();

        assert!(!repair(&places).unwrap());

        let written = std::fs::read(&places.plist).unwrap();
        assert_eq!(agent::program_of(&written), Some(gone));
    }
}
