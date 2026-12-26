use std::path::PathBuf;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

use crate::app_identity;

pub(crate) fn of<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, TrunkError> {
    let identifier = &app.config().identifier;
    let environment = app.state::<Environment>();
    refuse_the_users_own(identifier, &environment)?;
    if (cfg!(feature = "drive") || derives_the_users_own(identifier))
        && let Some(folder) = environment.path("TRUNK_DATA_DIR")
    {
        return Ok(folder);
    }

    app.path()
        .app_data_dir()
        .map_err(|error| TrunkError::new(Code::AppDataDir, error.to_string()))
}

/// The identifier derivation must agree with Tauri's resolver, or the app and the CLI
/// would silently run two stores.
pub(crate) fn of_reviews<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, TrunkError> {
    let environment = app.state::<Environment>();
    let derived = of_identifier(&app.config().identifier, &environment)?;
    if environment.value("TRUNK_DATA_DIR").is_some() {
        return Ok(derived);
    }

    let resolved = of(app)?;
    if derived != resolved {
        return Err(TrunkError::new(
            Code::DataDirDisagreement,
            format!(
                "identifier derives {}, the app resolves {}",
                derived.display(),
                resolved.display()
            ),
        ));
    }

    Ok(resolved)
}

/// The folder of the Trunk the user runs, whichever build asks.
pub(crate) fn of_released(environment: &Environment) -> Result<PathBuf, TrunkError> {
    named_or_derived(app_identity::RELEASED, environment)
}

/// A debug build under the released identifier derives the folder of the Trunk the user
/// runs, and could leave their reviews in a form that Trunk no longer opens.
pub(crate) fn refuse_the_users_own(
    identifier: &str,
    environment: &Environment,
) -> Result<(), TrunkError> {
    if !derives_the_users_own(identifier) || environment.path("TRUNK_DATA_DIR").is_some() {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::NoDataDir,
        "This debug build has the identifier of the Trunk you use and would open your own reviews and settings. Set TRUNK_DATA_DIR to a folder for its data, or start it with `just dev`, whose build keeps its own",
    ))
}

fn derives_the_users_own(identifier: &str) -> bool {
    cfg!(debug_assertions) && identifier == app_identity::RELEASED
}

/// The folder the Trunk built under `identifier` keeps its data in.
///
/// It is the one `TRUNK_DATA_DIR` names, or else the one Tauri's `app_data_dir` gives
/// the same identifier, which the CLI has to find with no app running.
pub(crate) fn of_identifier(
    identifier: &str,
    environment: &Environment,
) -> Result<PathBuf, TrunkError> {
    refuse_the_users_own(identifier, environment)?;

    named_or_derived(identifier, environment)
}

fn named_or_derived(identifier: &str, environment: &Environment) -> Result<PathBuf, TrunkError> {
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
