use std::path::{Component, Path, PathBuf};

use tauri::utils::config::BundleType;
use trunk_git::app_image;
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};
use trunk_update_release::Target;

pub(super) fn unsupported() -> TrunkError {
    TrunkError::new(
        Code::UpdateUnsupported,
        "Use the installer or package manager that installed Trunk. In-app updates are not enabled for this installation.",
    )
}

pub(super) fn target(environment: &Environment) -> Option<Target> {
    if cfg!(any(debug_assertions, feature = "drive")) {
        return None;
    }

    let executable = tauri::utils::platform::current_exe().ok()?;
    if !executable.is_file() || blocked_path(&executable) {
        return None;
    }

    let target = Build::of_this_program()?.target()?;
    let replaceable = match target {
        Target::MacAppleSilicon | Target::MacIntel => mac_bundle(&executable).is_some(),
        Target::WindowsSetup | Target::WindowsMsi => windows_local_executable(&executable),
        Target::LinuxAppImage => {
            let image = app_image(environment, &executable)?;

            !blocked_path(&image)
        }
    };

    replaceable.then_some(target)
}

/// The updater replaces the file `APPIMAGE` names, whichever program it belongs to.
fn app_image(environment: &Environment, executable: &Path) -> Option<PathBuf> {
    app_image::file_of(executable, environment)?
        .canonicalize()
        .ok()
}

struct Build {
    system: &'static str,
    processor: &'static str,
    bundle: BundleType,
}

impl Build {
    fn of_this_program() -> Option<Self> {
        Some(Self {
            system: std::env::consts::OS,
            processor: std::env::consts::ARCH,
            bundle: tauri::utils::platform::bundle_type()?,
        })
    }

    fn target(&self) -> Option<Target> {
        match (self.system, self.processor, &self.bundle) {
            ("macos", "aarch64", BundleType::App) => Some(Target::MacAppleSilicon),
            ("macos", "x86_64", BundleType::App) => Some(Target::MacIntel),
            ("windows", "x86_64", BundleType::Nsis) => Some(Target::WindowsSetup),
            ("windows", "x86_64", BundleType::Msi) => Some(Target::WindowsMsi),
            ("linux", "x86_64", BundleType::AppImage) => Some(Target::LinuxAppImage),
            _ => None,
        }
    }
}

fn blocked_path(path: &Path) -> bool {
    path.components().any(|part| {
        let Component::Normal(part) = part else {
            return false;
        };

        matches!(
            part.to_string_lossy().to_ascii_lowercase().as_str(),
            "volumes"
                | "apptranslocation"
                | "caskroom"
                | "cellar"
                | "nix"
                | "nix apps"
                | "home manager apps"
                | "snap"
                | "flatpak"
        )
    })
}

pub(super) fn mac_bundle(executable: &Path) -> Option<&Path> {
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;

    let replaceable = executable.is_absolute()
        && macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app"
        && !blocked_path(executable);

    replaceable.then_some(bundle)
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
