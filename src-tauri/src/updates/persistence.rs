use std::fs::File;
use std::io::Read;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use tauri::utils::config::BundleType;
use trunk_git::environment::Environment;

const FILE_NAME: &str = "trunk-updater.json";
const MAX_RECORD_BYTES: u64 = 8 * 1024;

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub adopted_for: Option<String>,
    pub intent: Option<Intent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Intent {
    pub from_version: String,
    pub to_version: String,
    pub target: String,
    pub artifact_sha256: String,
}

pub(super) fn load(dir: &Path) -> Result<Record, String> {
    let file = match File::open(dir.join(FILE_NAME)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Record::default()),
        Err(_) => return Err("Update state could not be read".into()),
    };
    let metadata = file
        .metadata()
        .map_err(|_| "Update state could not be inspected")?;
    if !metadata.is_file() || metadata.len() > MAX_RECORD_BYTES {
        return Err("Update state exceeds its supported size or is not a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Update state could not be read")?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err("Update state exceeds its supported size".into());
    }

    serde_json::from_slice(&bytes)
        .map_err(|_| "Update state is malformed; preserve it for recovery".into())
}

pub(super) fn save(dir: &Path, record: &Record) -> Result<(), String> {
    load(dir)?;
    let json = serde_json::to_string(record).map_err(|_| "Update state could not be encoded")?;
    if json.len() as u64 > MAX_RECORD_BYTES {
        return Err("Update state exceeds its supported size".into());
    }
    crate::storage::atomic_write_json(&dir.join(FILE_NAME), &json)
        .map_err(|_| "Update state could not be saved")?;
    #[cfg(unix)]
    File::open(dir)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| "Update state directory could not be synchronized")?;

    Ok(())
}

pub(super) fn installation(environment: &Environment) -> Option<(String, String)> {
    if cfg!(any(debug_assertions, feature = "drive")) {
        return None;
    }
    let executable = std::env::current_exe().ok()?.canonicalize().ok()?;
    if !executable.is_file() || blocked_path(&executable) {
        return None;
    }
    let bundle = tauri::utils::platform::bundle_type()?;
    let (target, installed) = match (std::env::consts::OS, std::env::consts::ARCH, bundle) {
        ("macos", arch @ ("aarch64" | "x86_64"), BundleType::App)
            if mac_bundle_executable(&executable) =>
        {
            (format!("darwin-{arch}"), executable)
        }
        ("windows", "x86_64", kind @ (BundleType::Msi | BundleType::Nsis)) => {
            if !windows_local_executable(&executable) {
                return None;
            }
            (format!("windows-x86_64-{kind}"), executable)
        }
        ("linux", "x86_64", BundleType::AppImage) => {
            let image = environment.path("APPIMAGE")?.canonicalize().ok()?;
            if !image.is_file() || blocked_path(&image) {
                return None;
            }
            ("linux-x86_64-appimage".into(), image)
        }
        _ => return None,
    };

    Some((target, installed.to_str()?.to_owned()))
}

fn blocked_path(path: &Path) -> bool {
    path.components().any(|part| {
        let Component::Normal(part) = part else {
            return false;
        };
        matches!(
            part.to_string_lossy().to_ascii_lowercase().as_str(),
            "volumes" | "apptranslocation" | "caskroom" | "cellar" | "nix" | "snap" | "flatpak"
        )
    })
}

fn mac_bundle_executable(path: &Path) -> bool {
    let Some(macos) = path.parent() else {
        return false;
    };
    let Some(contents) = macos.parent() else {
        return false;
    };
    let Some(bundle) = contents.parent() else {
        return false;
    };

    path.is_absolute()
        && macos.file_name().is_some_and(|name| name == "MacOS")
        && contents.file_name().is_some_and(|name| name == "Contents")
        && bundle
            .extension()
            .is_some_and(|extension| extension == "app")
        && !blocked_path(path)
}

#[cfg(windows)]
fn windows_local_executable(path: &Path) -> bool {
    let local = matches!(path.components().next(), Some(Component::Prefix(prefix))
        if matches!(prefix.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)));

    local
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
}

#[cfg(not(windows))]
const fn windows_local_executable(_path: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests;
