use std::fmt;

pub(crate) const RELEASED: &str = "com.joaofnds.trunk";

/// macOS files an app's preferences, caches and web data in folders named by its
/// identifier, and nothing removes them once the build is gone. A build under any
/// other identifier would start a set of them that outlives it.
const IDENTIFIERS: [&str; 3] = [
    RELEASED,
    "com.joaofnds.trunk.dev",
    "com.joaofnds.trunk.drive",
];

#[derive(Debug)]
pub(crate) struct UnknownIdentifier(String);

impl fmt::Display for UnknownIdentifier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} is not one of Trunk's identifiers ({}), and macOS would keep the folders it creates under it. Build with one of those, or drive the app through `just drive-build`",
            self.0,
            IDENTIFIERS.join(", ")
        )
    }
}

impl std::error::Error for UnknownIdentifier {}

pub(crate) fn refuse_unknown(identifier: &str) -> Result<(), UnknownIdentifier> {
    if IDENTIFIERS.contains(&identifier) {
        return Ok(());
    }

    Err(UnknownIdentifier(identifier.to_owned()))
}

#[cfg(test)]
mod tests;
