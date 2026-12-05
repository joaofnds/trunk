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

/// Where the secret is kept.
#[must_use]
pub fn path() -> PathBuf {
    within(&trunk_review::reviewdb::data_dir_for(
        crate::app_identity::RELEASED,
    ))
}

/// Where the secret is kept in the data folder `data`.
#[must_use]
pub fn within(data: &Path) -> PathBuf {
    data.join(NAME)
}

/// A secret, which nothing prints: its `Debug` says only that it is one.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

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
    pub fn fresh() -> io::Result<Self> {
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
    pub fn read(path: &Path) -> Option<Self> {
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
    pub fn write(&self, path: &Path) -> io::Result<()> {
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
    #[must_use]
    pub fn admits(&self, target: &str) -> bool {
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
    pub fn target(&self, listener: &str) -> String {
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
mod tests {
    use super::*;

    const WRITTEN: &str = "0123456789abcdef0123456789abcdef";

    fn secret() -> Secret {
        Secret::parse(WRITTEN).unwrap()
    }

    macro_rules! admits {
        ($($name:ident: $target:expr => $admitted:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(secret().admits(&$target), $admitted);
                }
            )*
        };
    }

    admits! {
        a_target_that_starts_with_the_secret_is_admitted: format!("/{WRITTEN}/hello") => true;
        the_secret_alone_is_admitted: format!("/{WRITTEN}") => true;
        the_secret_and_a_slash_is_admitted: format!("/{WRITTEN}/") => true;
        the_secret_and_a_query_is_admitted: format!("/{WRITTEN}?a=1") => true;
        the_root_without_the_secret_is_refused: "/" => false;
        a_path_without_the_secret_is_refused: "/hello" => false;
        an_empty_target_is_refused: "" => false;
        a_target_with_another_secret_of_the_same_length_is_refused:
            format!("/{}0/", &WRITTEN[..WRITTEN.len() - 1]) => false;
        a_target_with_the_secret_and_more_in_the_same_segment_is_refused:
            format!("/{WRITTEN}0/") => false;
        a_target_with_only_the_start_of_the_secret_is_refused:
            format!("/{}", &WRITTEN[..8]) => false;
    }

    #[test]
    fn a_fresh_secret_is_256_bits_in_hex_and_differs_each_time() {
        let one = Secret::fresh().unwrap();
        let other = Secret::fresh().unwrap();

        assert_eq!(one.0.len(), 64);
        assert!(one.0.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(one, other);
    }

    #[cfg(unix)]
    #[test]
    fn a_written_secret_is_read_back_and_only_its_owner_may_read_it() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("data").join(NAME);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "an older file anyone could read").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

        secret().write(&path).unwrap();

        assert_eq!(Secret::read(&path), Some(secret()));
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn no_file_a_short_one_or_one_with_other_characters_is_no_secret() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(NAME);

        assert_eq!(Secret::read(&path), None);
        std::fs::write(&path, "short").unwrap();
        assert_eq!(Secret::read(&path), None);
        std::fs::write(&path, format!("{WRITTEN}/../x")).unwrap();
        assert_eq!(Secret::read(&path), None);
    }

    #[test]
    fn a_secret_prints_as_no_more_than_that_it_is_one() {
        assert_eq!(format!("{:?}", secret()), "Secret(..)");
    }

    #[test]
    fn the_serve_target_puts_the_secret_after_the_listener() {
        assert_eq!(
            secret().target("http://127.0.0.1:47811"),
            format!("http://127.0.0.1:47811/{WRITTEN}")
        );
    }
}
