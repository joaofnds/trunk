use std::path::PathBuf;

use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

/// The folders `environment` names.
pub(crate) fn folders(environment: &Environment) -> Result<Folders, TrunkError> {
    let home = environment.path("HOME").ok_or_else(no_home)?;
    let data = trunk_review::reviewdb::data_dir_for(crate::app_identity::RELEASED, environment)?;

    Folders::try_from(Named { home, data })
}

/// The folders an environment names, which may be relative.
pub(crate) struct Named {
    /// The account's home.
    pub home: PathBuf,
    /// The released Trunk's data folder.
    pub data: PathBuf,
}

/// The folders sharing keeps its files in, both absolute, since the plist hands the
/// data folder to a listener launchd starts in another working folder than Trunk's.
#[derive(Debug)]
pub(crate) struct Folders {
    /// This account's home, which holds the launch agent.
    pub(super) home: PathBuf,
    /// The folder the released Trunk keeps its data in, which holds the listener's files.
    pub(super) data: PathBuf,
}

impl TryFrom<Named> for Folders {
    type Error = TrunkError;

    fn try_from(Named { home, data }: Named) -> Result<Self, TrunkError> {
        if !home.is_absolute() {
            return Err(no_home());
        }
        if !data.is_absolute() {
            return Err(no_data());
        }

        Ok(Self { home, data })
    }
}

fn no_home() -> TrunkError {
    TrunkError::new(
        Code::NoHome,
        "Trunk cannot tell this account's home folder, as HOME names no absolute folder",
    )
}

fn no_data() -> TrunkError {
    TrunkError::new(
        Code::NoDataDir,
        "Trunk cannot tell its data folder, as TRUNK_DATA_DIR names no absolute folder",
    )
}

#[cfg(test)]
mod tests;
