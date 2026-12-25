use git2::{Config, ConfigEntry, ErrorCode};

/// What the boolean setting `name` says, or `None` where nothing sets it.
///
/// # Errors
///
/// Fails when the setting holds something other than a boolean.
pub fn boolean(config: &Config, name: &str) -> Result<Option<bool>, git2::Error> {
    match config.get_bool(name) {
        Ok(on) => Ok(Some(on)),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The value `entry` holds, which is `true` for a setting written with no value, as git
/// takes it.
///
/// # Errors
///
/// Fails when the value is not UTF-8.
#[expect(
    clippy::disallowed_methods,
    reason = "the check above it rules out the entry with no value"
)]
pub fn value_of<'entry>(entry: &'entry ConfigEntry<'_>) -> Result<&'entry str, git2::Error> {
    if entry.has_value() {
        entry.value()
    } else {
        Ok("true")
    }
}

#[cfg(test)]
mod tests;
