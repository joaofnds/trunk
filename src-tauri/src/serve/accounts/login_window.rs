use std::io;

const LOGIN_WINDOW: &str = "/Library/Preferences/com.apple.loginwindow.plist";

pub(super) fn offers_guest() -> io::Result<bool> {
    guest_enabled(preferences()?.as_deref())
}

fn preferences() -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(LOGIN_WINDOW) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// A Mac with no such `preferences` has never offered the guest account.
fn guest_enabled(preferences: Option<&[u8]>) -> io::Result<bool> {
    let Some(preferences) = preferences else {
        return Ok(false);
    };

    let preferences: plist::Value = plist::from_bytes(preferences).map_err(|error| {
        io::Error::other(format!(
            "the login window's preferences could not be read: {error}"
        ))
    })?;
    let enabled = preferences
        .as_dictionary()
        .and_then(|preferences| preferences.get("GuestEnabled"));

    Ok(match enabled {
        Some(plist::Value::Boolean(enabled)) => *enabled,
        Some(plist::Value::Integer(enabled)) => enabled.as_signed() != Some(0),
        _ => false,
    })
}

#[cfg(test)]
mod tests;
