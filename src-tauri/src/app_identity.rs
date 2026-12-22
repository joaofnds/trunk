//! The bundle identifiers Trunk runs under.

/// The released build's identifier, the only build that shares.
pub const RELEASED: &str = "com.joaofnds.trunk";

/// macOS files an app's preferences, caches and web data in folders named by its
/// identifier, and nothing removes them once the build is gone. A build under any
/// other identifier would start a set of them that outlives it.
const IDENTIFIERS: [&str; 3] = [
    RELEASED,
    "com.joaofnds.trunk.dev",
    "com.joaofnds.trunk.drive",
];

pub fn refuse_unknown(identifier: &str) -> Result<(), String> {
    if IDENTIFIERS.contains(&identifier) {
        return Ok(());
    }

    Err(format!(
        "{identifier} is not one of Trunk's identifiers ({}), and macOS would keep the folders it creates under it. Build with one of those, or drive the app through `just drive-build`",
        IDENTIFIERS.join(", ")
    ))
}

#[cfg(test)]
mod tests;
