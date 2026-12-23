const UNKNOWN_ESCAPE: &str = "a quoted path holds an unknown escape";
const BROKEN_OCTAL: &str = "a quoted path holds a broken octal escape";

/// A path as git prints it in its porcelain and patch headers: in double quotes with C
/// escapes when it holds a byte that needs one, else as it is.
///
/// # Errors
///
/// Returns what breaks the quoting, for the caller to name in its own error.
pub fn unquote(field: &[u8]) -> Result<Vec<u8>, &'static str> {
    let Some(quoted) = field.strip_prefix(b"\"") else {
        return Ok(field.to_vec());
    };
    let quoted = quoted
        .strip_suffix(b"\"")
        .ok_or("a quoted path has no closing quote")?;

    let mut path = Vec::with_capacity(quoted.len());
    let mut bytes = quoted.iter().copied();
    while let Some(byte) = bytes.next() {
        path.push(match byte {
            b'\\' => escaped(&mut bytes)?,
            _ => byte,
        });
    }

    Ok(path)
}

/// The byte the escape after a backslash stands for.
fn escaped(bytes: &mut impl Iterator<Item = u8>) -> Result<u8, &'static str> {
    let escape = bytes.next().ok_or("a quoted path ends in a backslash")?;

    match escape {
        b'a' => Ok(0x07),
        b'b' => Ok(0x08),
        b't' => Ok(b'\t'),
        b'n' => Ok(b'\n'),
        b'v' => Ok(0x0b),
        b'f' => Ok(0x0c),
        b'r' => Ok(b'\r'),
        b'"' | b'\\' => Ok(escape),
        b'0'..=b'3' => {
            let (high, middle, low) = (escape - b'0', octal_digit(bytes)?, octal_digit(bytes)?);

            Ok(high * 64 + middle * 8 + low)
        }
        _ => Err(UNKNOWN_ESCAPE),
    }
}

fn octal_digit(bytes: &mut impl Iterator<Item = u8>) -> Result<u8, &'static str> {
    match bytes.next() {
        Some(digit @ b'0'..=b'7') => Ok(digit - b'0'),
        _ => Err(BROKEN_OCTAL),
    }
}

#[cfg(test)]
mod tests;
