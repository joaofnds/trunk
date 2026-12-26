use std::process::Stdio;

use git2::Repository;

use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output, refusal};

/// The configuration the user's git reads, which libgit2 can read differently: it
/// skips `GIT_CONFIG_GLOBAL` and the `includeIf` conditions it does not know.
#[derive(Debug, PartialEq, Eq)]
pub struct UserConfig(Vec<(String, Option<String>)>);

impl UserConfig {
    /// Reads the entries whose names match `pattern`, an extended regular expression.
    ///
    /// # Errors
    ///
    /// Returns `code` carrying git's own message when `users_git` will not run or cannot
    /// read the configuration.
    pub fn read(
        repo: &Repository,
        pattern: &str,
        code: Code,
        users_git: UsersGit,
    ) -> Result<Self, TrunkError> {
        let mut git = users_git(repo);
        git.args(["config", "--null", "--get-regexp", pattern]);

        let listed = output(&mut git, Stdio::null())
            .map_err(|error| TrunkError::new(code, error.to_string()))?;
        if listed.status.success() {
            return Ok(Self::parse(&listed.stdout));
        }

        match listed.status.code() {
            Some(1) => Ok(Self(Vec::new())),
            _ => Err(TrunkError::new(code, refusal(&listed))),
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

    #[must_use]
    pub fn is_set(&self, name: &str) -> bool {
        self.0.iter().any(|(entry, _)| entry == name)
    }

    /// The value git uses for `name`, the last one set. A name set with no value, which git
    /// reads as true, has none here and answers `is_set`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .rev()
            .find(|(entry, _)| entry == name)
            .and_then(|(_, value)| value.as_deref())
    }
}

#[cfg(test)]
mod tests;
