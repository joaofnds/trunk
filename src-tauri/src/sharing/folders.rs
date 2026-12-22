use std::path::PathBuf;

use trunk_git::environment::Environment;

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

/// The folders sharing keeps its files in, both absolute, since the plist hands the
/// data folder to a listener launchd starts in another working folder than Trunk's.
#[derive(Debug)]
pub struct Folders {
    /// This account's home, which holds the launch agent.
    pub(super) home: PathBuf,
    /// The folder the released Trunk keeps its data in, which holds the listener's files.
    pub(super) data: PathBuf,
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

const NO_HOME: &str =
    "Trunk cannot tell this account's home folder, as HOME names no absolute folder";

const NO_DATA: &str =
    "Trunk cannot tell its data folder, as TRUNK_DATA_DIR names no absolute folder";

#[cfg(test)]
mod tests;
