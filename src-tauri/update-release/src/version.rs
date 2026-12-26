use semver::Version;

use crate::Error;

/// # Errors
/// Rejects a pre-release, build metadata and text that is not a version.
pub fn stable_version(text: &str) -> Result<Version, Error> {
    Version::parse(text)
        .ok()
        .filter(|version| version.pre.is_empty() && version.build.is_empty())
        .ok_or_else(|| Error::Version(text.to_owned()))
}
