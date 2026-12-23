use std::io;

/// The node of the accounts this Mac keeps itself.
const THIS_MACS_NODE: &str = "/Local/Default";

/// The node of each directory server in the search paths dscl printed as `printed`,
/// once each.
///
/// # Errors
///
/// Returns why when `printed` is not what dscl prints.
pub(super) fn named(printed: &[u8]) -> io::Result<Vec<String>> {
    let paths: SearchPaths = plist::from_bytes(printed)
        .map_err(|error| io::Error::other(format!("dscl printed no search path: {error}")))?;

    let mut directories: Vec<String> = Vec::new();
    for node in paths.in_effect.into_iter().chain(paths.custom) {
        if node != THIS_MACS_NODE && !directories.contains(&node) {
            directories.push(node);
        }
    }

    Ok(directories)
}

/// The search paths dscl prints for the `/Search` node. Each is a list of nodes. A
/// custom path it does not print is none, and so not in effect.
#[derive(serde::Deserialize)]
struct SearchPaths {
    #[serde(rename = "dsAttrTypeStandard:SearchPath")]
    in_effect: Vec<String>,
    #[serde(rename = "dsAttrTypeStandard:CSPSearchPath", default)]
    custom: Vec<String>,
}

#[cfg(test)]
mod tests;
