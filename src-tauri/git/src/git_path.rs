use std::collections::HashSet;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ts_rs::TS;

use crate::error::{Code, TrunkError};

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

/// Escapes the bytes that are not UTF-8.
impl fmt::Display for GitPath {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&display_git_path(&self.0).text)
    }
}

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

impl Serialize for GitPath {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        match self.as_text() {
            Some(text) => text.serialize(out),
            None => self.0.serialize(out),
        }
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

impl From<&Path> for GitPath {
    fn from(path: &Path) -> Self {
        path.as_os_str().as_encoded_bytes().into()
    }
}

impl From<&str> for GitPath {
    fn from(path: &str) -> Self {
        path.as_bytes().into()
    }
}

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
    let path = Path::new(std::str::from_utf8(bytes).map_err(|error| {
        TrunkError::new(
            Code::InvalidPath,
            format!("Invalid filename on this platform: {error}"),
        )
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

/// A status names a repository nested in this one with a slash at the end, which the
/// index refuses.
#[must_use]
pub fn index_name(path: &Path) -> &Path {
    path.components().as_path()
}

pub(crate) fn selected_paths(paths: &[GitPath]) -> Result<HashSet<&Path>, TrunkError> {
    paths.iter().map(GitPath::as_path).collect()
}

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

impl From<&GitPath> for ShownPath {
    fn from(path: &GitPath) -> Self {
        display_git_path(path.as_bytes())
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
