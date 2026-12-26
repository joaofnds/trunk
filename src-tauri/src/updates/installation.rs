use std::path::{Component, Path};

use tauri::utils::config::BundleType;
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
        Target::MacAppleSilicon | Target::MacIntel => mac_bundle_executable(&executable),
        Target::WindowsSetup | Target::WindowsMsi => windows_local_executable(&executable),
        Target::LinuxAppImage => {
            let image = environment.path("APPIMAGE")?.canonicalize().ok()?;

            image.is_file() && !blocked_path(&image)
        }
    };

    replaceable.then_some(target)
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
