//! The secret a sharing listener admits requests by.
//!
//! Turn On writes a fresh one to a file only this account reads and maps the sharing
//! port to the listener at a path that starts with it. Tailscale Serve keeps that
//! path in front of every request it forwards, so a request that carries it came
//! through Serve, and one from another account or a container on this Mac, which
//! reaches the loopback port directly, does not
//! (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`,
//! under Trust).

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// The file's name beside the last-exit line, in the released build's data
/// directory, which every build that turns sharing on or off writes.
const NAME: &str = "sharing-secret";

/// How many random bytes a fresh secret holds, written as two hex digits each.
const BYTES: usize = 32;

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// The fewest characters a secret read back may have: 128 bits in hex.
const SHORTEST: usize = 32;

/// Where the secret is kept in the data folder `data`.
#[must_use]
pub(crate) fn within(data: &Path) -> PathBuf {
    data.join(NAME)
}

/// A secret, which nothing prints: its `Debug` says only that it is one.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Secret(String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

impl Secret {
    /// A secret no one has seen, from the system's random source.
    ///
    /// # Errors
    ///
    /// Returns why when the random source cannot be read.
    pub(crate) fn fresh() -> io::Result<Self> {
        let mut bytes = [0; BYTES];
        std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;

        let mut hex = String::with_capacity(2 * BYTES);
        for byte in bytes {
            hex.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
            hex.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
        }

        Ok(Self(hex))
    }

    /// The secret written at `path`, or `None` when there is none, it cannot be
    /// read, or what is there is no secret, so a listener that reads none lets
    /// nothing in.
    #[must_use]
    pub(crate) fn read(path: &Path) -> Option<Self> {
        let written = std::fs::read_to_string(path).ok()?;
        Self::parse(written.trim())
    }

    fn parse(text: &str) -> Option<Self> {
        let url_safe = text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');

        (url_safe && text.len() >= SHORTEST).then(|| Self(text.to_owned()))
    }

    /// Write the secret to `path`, readable and writable by this account alone,
    /// in place of any file there.
    ///
    /// # Errors
    ///
    /// Returns why when it cannot be written.
    pub(crate) fn write(&self, path: &Path) -> io::Result<()> {
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory)?;
        }
        remove(path)?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);

        options.open(path)?.write_all(self.0.as_bytes())
    }

    /// Whether `target`, a request's path, starts with this secret: `/<secret>` and
    /// then the end, a `/` or a `?`. The secret is compared in the same time however
    /// much of it matches.
    #[cfg(unix)]
    #[must_use]
    pub(crate) fn admits(&self, target: &str) -> bool {
        let secret = self.0.as_bytes();
        let split = target
            .strip_prefix('/')
            .and_then(|after| Some((after.get(..secret.len())?, after.get(secret.len()..)?)));
        let Some((candidate, rest)) = split else {
            return false;
        };

        let differences = candidate
            .bytes()
            .zip(secret)
            .fold(0, |differences, (one, other)| differences | (one ^ other));
        let ends_there = rest.is_empty() || rest.starts_with('/') || rest.starts_with('?');

        differences == 0 && ends_there
    }

    /// The Serve target that reaches the listener at `listener` through this
    /// secret.
    #[must_use]
    pub(crate) fn target(&self, listener: &str) -> String {
        format!("{listener}/{}", self.0)
    }
}

/// Remove the secret at `path`, which is no error when there is none.
fn remove(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
