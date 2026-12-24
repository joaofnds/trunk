use std::io::ErrorKind;

use super::agent;
use super::host::Places;

/// Point a plist whose program no longer exists at `places.program`.
///
/// So a listener whose app was moved or renamed starts at the next login. A plist
/// whose program is still there is left as it is, and so is every plist when this
/// Trunk may not share. Returns whether it rewrote the plist.
///
/// # Errors
///
/// Returns why when the plist cannot be read or rewritten.
pub(crate) fn repair(places: &Places) -> std::io::Result<bool> {
    if places.cannot_share.is_some() {
        return Ok(false);
    }

    let written = match std::fs::read(&places.plist) {
        Ok(written) => written,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    let Some(named) = agent::program_of(&written) else {
        return Ok(false);
    };

    if named.exists() || named == places.program {
        return Ok(false);
    }

    std::fs::write(&places.plist, agent::written(&places.program, &places.data))?;
    Ok(true)
}

#[cfg(test)]
mod tests;
