use std::path::{Component, Path};

use tauri::utils::config::BundleType;
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Installation {
    pub(super) target: String,
    pub(super) path: String,
}

pub(super) fn unsupported() -> TrunkError {
    TrunkError::new(
        Code::UpdateUnsupported,
        "Use the installer or package manager that installed Trunk. In-app updates are not enabled for this installation.",
    )
}

pub(super) fn installation(environment: &Environment) -> Option<Installation> {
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

    Some(Installation {
        target,
        path: installed.to_str()?.to_owned(),
    })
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
