use std::io::ErrorKind;

use super::agent;
use super::host::Places;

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

    std::fs::write(&places.plist, places.job().plist())?;

    Ok(true)
}

#[cfg(test)]
mod tests;
