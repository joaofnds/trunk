//! The folders the application keeps its own files in.

use std::path::PathBuf;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

/// The folder of the preferences and of the record of a pending update.
///
/// A drive instance keeps them under the `TRUNK_DATA_DIR` its launcher gives it, beside
/// its review store, so parallel instances share nothing.
pub(crate) fn of<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, TrunkError> {
    #[cfg(feature = "drive")]
    if let Some(folder) = app.state::<Environment>().path("TRUNK_DATA_DIR") {
        return Ok(folder);
    }

    app.path()
        .app_data_dir()
        .map_err(|error| TrunkError::new(Code::AppDataDir, error.to_string()))
}

/// The folder of the review store. `TRUNK_DATA_DIR` is authoritative on both
/// sides (see `reviewdb::data_dir_for`); otherwise the identifier derivation
/// must agree with Tauri's resolver, since a disagreement means the app and
/// the CLI would silently run two stores, so it is refused.
pub(crate) fn of_reviews<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, TrunkError> {
    let environment = app.state::<Environment>();
    let derived = trunk_review::reviewdb::data_dir_for(&app.config().identifier, &environment)?;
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
