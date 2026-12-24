use std::path::Path;

use trunk_git::error::{Code, TrunkError};

use super::{UserGit, refusal};

/// The configuration the user's git reads, which libgit2 can read differently: it
/// skips `GIT_CONFIG_GLOBAL` and the `includeIf` conditions it does not know.
#[derive(PartialEq, Eq)]
pub(crate) struct UserConfig(Vec<(String, Option<String>)>);

impl UserConfig {
    /// Reads the entries whose names match `pattern`, an extended regular expression.
    ///
    /// # Errors
    ///
    /// Returns `code` with the reason git would not start, or with [`refusal`] when
    /// git cannot read the configuration.
    pub(crate) fn read(
        dir: impl AsRef<Path>,
        pattern: &str,
        code: Code,
    ) -> Result<Self, TrunkError> {
        let output = UserGit::in_dir(dir)
            .args(["config", "--null", "--get-regexp", pattern])
            .output()
            .map_err(|e| TrunkError::new(code, e.to_string()))?;
        if output.status.success() {
            return Ok(Self::parse(&output.stdout));
        }

        match output.status.code() {
            Some(1) => Ok(Self(Vec::new())),
            _ => Err(TrunkError::new(code, refusal(&output))),
        }
    }

    fn parse(listing: &[u8]) -> Self {
        let entries = String::from_utf8_lossy(listing)
            .split_terminator('\0')
            .map(|entry| match entry.split_once('\n') {
                Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
                None => (entry.to_owned(), None),
            })
            .collect();

        Self(entries)
    }

    /// Whether `name` is set at all, with or without a value.
    #[must_use]
    pub(crate) fn is_set(&self, name: &str) -> bool {
        self.0.iter().any(|(entry, _)| entry == name)
    }

    /// The value git uses for `name`, the last one set. A name set with no value, which git
    /// reads as true, has none here and answers `is_set`.
    #[must_use]
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .rev()
            .find(|(entry, _)| entry == name)
            .and_then(|(_, value)| value.as_deref())
    }
}

#[cfg(test)]
mod tests;
