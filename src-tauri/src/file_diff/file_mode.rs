use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
pub enum FileMode {
    Plain,
    Executable,
    Link,
    Submodule,
}

impl FileMode {
    pub(super) const fn of(mode: git2::FileMode) -> Option<Self> {
        match mode {
            git2::FileMode::Blob | git2::FileMode::BlobGroupWritable => Some(Self::Plain),
            git2::FileMode::BlobExecutable => Some(Self::Executable),
            git2::FileMode::Link => Some(Self::Link),
            git2::FileMode::Commit => Some(Self::Submodule),
            git2::FileMode::Tree | git2::FileMode::Unreadable => None,
        }
    }
}

#[cfg(test)]
mod tests;
