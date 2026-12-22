//! The variables a process was started with, read once where it starts.
//!
//! Code below an entry point takes this value, so a caller that names its own folders
//! gets those and never the ones in the shell that started it.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

#[derive(Debug, Clone, Default)]
pub struct Environment(HashMap<OsString, OsString>);

impl Environment {
    /// Every variable this process has now.
    #[must_use]
    #[expect(
        clippy::disallowed_methods,
        reason = "this is the one place that reads them all"
    )]
    pub fn of_this_process() -> Self {
        std::env::vars_os().collect()
    }

    #[must_use]
    pub fn value(&self, name: &str) -> Option<&OsStr> {
        self.0.get(&spelled(name.into())).map(OsString::as_os_str)
    }

    /// The value of `name`, when it is UTF-8.
    #[must_use]
    pub fn text(&self, name: &str) -> Option<String> {
        self.value(name)?.to_str().map(str::to_owned)
    }

    #[must_use]
    pub fn path(&self, name: &str) -> Option<PathBuf> {
        self.value(name).map(PathBuf::from)
    }
}

impl<K: Into<OsString>, V: Into<OsString>> FromIterator<(K, V)> for Environment {
    fn from_iter<T: IntoIterator<Item = (K, V)>>(variables: T) -> Self {
        Self(
            variables
                .into_iter()
                .map(|(name, value)| (spelled(name.into()), value.into()))
                .collect(),
        )
    }
}

/// Windows finds a variable whatever case its name is written in.
fn spelled(name: OsString) -> OsString {
    if cfg!(windows) {
        name.to_ascii_uppercase()
    } else {
        name
    }
}

#[cfg(test)]
mod tests;
