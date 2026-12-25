use semver::Version;

use crate::Error;

const DOWNLOADS: &str = "https://github.com/joaofnds/trunk/releases/download";

/// # Errors
/// Rejects a pre-release, build metadata and any other spelling of a version.
pub fn stable_version(text: &str) -> Result<Version, Error> {
    let version = Version::parse(text).map_err(|_| Error::Version)?;
    if !version.pre.is_empty() || !version.build.is_empty() || version.to_string() != text {
        return Err(Error::Version);
    }

    Ok(version)
}

#[must_use]
pub fn release_file<'a>(version: &Version, url: &'a str) -> Option<&'a str> {
    url.strip_prefix(&format!("{DOWNLOADS}/v{version}/"))
        .filter(|name| is_release_file_name(name))
}

#[must_use]
pub fn is_release_file_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}
