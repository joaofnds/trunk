use std::path::PathBuf;

use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

/// The folder the Trunk built under `identifier` keeps its store in.
///
/// It is the one `TRUNK_DATA_DIR` names, or else the one Tauri's `app_data_dir` gives
/// the same identifier, which the CLI has to find with no app running.
///
/// # Errors
///
/// Returns `no_data_dir` when `environment` names neither a data folder nor the home
/// or data root the system's own would be under.
pub fn data_dir_for(identifier: &str, environment: &Environment) -> Result<PathBuf, TrunkError> {
    if let Some(named) = environment.path("TRUNK_DATA_DIR") {
        return Ok(named);
    }

    Ok(system_root(environment)?.join(identifier))
}

#[cfg(target_os = "macos")]
fn system_root(environment: &Environment) -> Result<PathBuf, TrunkError> {
    Ok(required(environment, "HOME")?.join("Library/Application Support"))
}

#[cfg(target_os = "windows")]
fn system_root(environment: &Environment) -> Result<PathBuf, TrunkError> {
    required(environment, "APPDATA")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_root(environment: &Environment) -> Result<PathBuf, TrunkError> {
    match environment.path("XDG_DATA_HOME") {
        Some(root) if !root.as_os_str().is_empty() => Ok(root),
        _ => Ok(required(environment, "HOME")?.join(".local/share")),
    }
}

fn required(environment: &Environment, name: &str) -> Result<PathBuf, TrunkError> {
    environment.path(name).ok_or_else(|| {
        TrunkError::new(
            Code::NoDataDir,
            format!("{name} is not set, so Trunk cannot tell its data folder"),
        )
    })
}

#[cfg(test)]
mod tests;
