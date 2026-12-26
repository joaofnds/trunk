use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::error::{Code, TrunkError};

/// A path from the repository's root as git holds it, bytes that need not be UTF-8.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(as = "SentPath")]
pub struct GitPath(Vec<u8>);

impl GitPath {
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// # Errors
    ///
    /// Returns `invalid_path` where [`git_path`] does.
    pub fn as_path(&self) -> Result<&Path, TrunkError> {
        git_path(&self.0)
    }

    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        std::str::from_utf8(&self.0).ok()
    }
}

impl AsRef<[u8]> for GitPath {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// The window sends a path's text, or its bytes where the text it shows escapes some.
#[derive(Deserialize, TS)]
#[serde(untagged)]
enum SentPath {
    Text(String),
    Bytes(Vec<u8>),
}

impl<'de> Deserialize<'de> for GitPath {
    fn deserialize<D: Deserializer<'de>>(sent: D) -> Result<Self, D::Error> {
        Ok(Self(match SentPath::deserialize(sent)? {
            SentPath::Text(path) => path.into_bytes(),
            SentPath::Bytes(bytes) => bytes,
        }))
    }
}

impl From<Vec<u8>> for GitPath {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl From<&[u8]> for GitPath {
    fn from(bytes: &[u8]) -> Self {
        Self(bytes.to_vec())
    }
}

impl From<&str> for GitPath {
    fn from(path: &str) -> Self {
        path.as_bytes().into()
    }
}

/// Git paths are bytes on Unix. Keep that identity at the filesystem and
/// index boundary and reject wire values that cannot name a repository file.
///
/// # Errors
///
/// Returns `invalid_path` for an empty, absolute or parent-relative path, or one holding
/// a NUL.
pub fn git_path(bytes: &[u8]) -> Result<&Path, TrunkError> {
    #[cfg(unix)]
    let path = {
        use std::os::unix::ffi::OsStrExt;
        Path::new(std::ffi::OsStr::from_bytes(bytes))
    };
    #[cfg(not(unix))]
    let path =
        Path::new(std::str::from_utf8(bytes).map_err(|_| {
            TrunkError::new(Code::InvalidPath, "Invalid filename on this platform")
        })?);

    if bytes.is_empty()
        || bytes.contains(&0)
        || !path
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return Err(TrunkError::new(
            Code::InvalidPath,
            "Expected a relative file path",
        ));
    }

    Ok(path)
}

/// The name the index holds `path` under. A status names a repository nested in this one
/// with a slash at the end, which the index refuses.
#[must_use]
pub fn index_name(path: &Path) -> &Path {
    path.components().as_path()
}

pub(crate) fn selected_paths(paths: &[impl AsRef<[u8]>]) -> Result<HashSet<&Path>, TrunkError> {
    paths.iter().map(|p| git_path(p.as_ref())).collect()
}

/// A path as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ShownPath {
    #[serde(rename = "path")]
    pub text: String,
    /// Set only when the shown path escapes some of its bytes.
    #[serde(rename = "path_bytes", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bytes: Option<Vec<u8>>,
}

impl From<&str> for ShownPath {
    fn from(path: &str) -> Self {
        Self {
            text: path.to_owned(),
            bytes: None,
        }
    }
}

#[must_use]
pub fn display_git_path(bytes: &[u8]) -> ShownPath {
    std::str::from_utf8(bytes).map_or_else(
        |_| ShownPath {
            text: bytes.escape_ascii().to_string(),
            bytes: Some(bytes.to_vec()),
        },
        ShownPath::from,
    )
}

/// The path a file moved from, as the window shows it, and nothing where it did not move.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ShownOldPath {
    #[serde(rename = "old_path")]
    pub text: Option<String>,
    #[serde(rename = "old_path_bytes", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bytes: Option<Vec<u8>>,
}

#[must_use]
pub fn display_old_git_path(bytes: Option<&[u8]>) -> ShownOldPath {
    bytes
        .map(display_git_path)
        .map_or_else(ShownOldPath::default, |path| ShownOldPath {
            text: Some(path.text),
            bytes: path.bytes,
        })
}

#[cfg(test)]
mod tests;
