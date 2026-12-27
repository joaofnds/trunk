use std::io;

const THIS_MACS_NODE: &str = "/Local/Default";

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

/// A custom path dscl does not print for `/Search` is not in effect.
#[derive(serde::Deserialize)]
struct SearchPaths {
    #[serde(rename = "dsAttrTypeStandard:SearchPath")]
    in_effect: Vec<String>,
    #[serde(rename = "dsAttrTypeStandard:CSPSearchPath", default)]
    custom: Vec<String>,
}

#[cfg(test)]
mod tests;
