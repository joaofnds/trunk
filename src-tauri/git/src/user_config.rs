use git2::Repository;

use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or, refusal};

/// libgit2 skips `GIT_CONFIG_GLOBAL` and the `includeIf` conditions it does not know, so
/// these are the entries the user's git reads.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct UserConfig(Vec<(String, Option<String>)>);

impl UserConfig {
    /// `pattern` is an extended regular expression.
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

        let listed = output_or(&mut git, code)?;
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
            .map(named_value)
            .collect();

        Self(entries)
    }

    #[must_use]
    pub fn is_set(&self, name: &str) -> bool {
        self.0.iter().any(|(entry, _)| entry == name)
    }

    /// A name set with no value, which git reads as true, has none here and answers
    /// `is_set`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .rev()
            .find(|(entry, _)| entry == name)
            .and_then(|(_, value)| value.as_deref())
    }
}

fn named_value(entry: &str) -> (String, Option<String>) {
    match entry.split_once('\n') {
        Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
        None => (entry.to_owned(), None),
    }
}

#[cfg(test)]
mod tests;
