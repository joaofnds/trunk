use objc2_foundation::NSProcessInfo;
use tauri_plugin_updater::Update;
use trunk_git::error::{Code, TrunkError};

use super::network::untrusted;

pub(super) type Version = [u64; 3];

pub(super) fn running() -> Version {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();

    [
        version.majorVersion,
        version.minorVersion,
        version.patchVersion,
    ]
    .map(|part| u64::try_from(part).expect("macOS numbers its versions from zero"))
}

pub(super) fn refuse_unsupported(update: &Update, running: Version) -> Result<(), TrunkError> {
    let platform = &update.raw_json["platforms"][&update.target];
    let minimum = platform["minimumOsVersion"]
        .as_str()
        .ok_or_else(|| untrusted("The update feed does not say which macOS it needs"))?;
    let needed = minimum
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<u64>, _>>()
        .map_err(|error| {
            untrusted(format!(
                "The update feed names an unreadable macOS version, {minimum}: {error}"
            ))
        })?;
    if needed.as_slice() > running.as_slice() {
        return Err(TrunkError::new(
            Code::UpdateUnsupported,
            format!(
                "Trunk {} needs macOS {minimum} or newer, so this Mac keeps version {}.",
                update.version, update.current_version
            ),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests;
