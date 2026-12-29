use std::io::{BufRead, Read};

use trunk_git::widen;

pub(super) fn next_line(output: &mut impl BufRead) -> std::io::Result<Vec<u8>> {
    let mut line = Vec::new();
    if output.read_until(b'\n', &mut line)? == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "the connection ended before its server answered",
        ));
    }

    if line.ends_with(b"\n") {
        line.pop();
    }

    Ok(line)
}

/// The bytes are kept as they arrive, so what a server says of their number reserves no
/// memory.
pub(super) fn following(output: &mut impl BufRead, length: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let read = output.take(length).read_to_end(&mut bytes)?;
    if widen::size(read) < length {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "the connection ended in the middle of a reply",
        ));
    }

    Ok(bytes)
}
