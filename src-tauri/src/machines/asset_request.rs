use super::Name;
use crate::asset::Asset;

/// A file the window asks for through the asset protocol, in a repository on
/// another machine.
#[derive(Debug, PartialEq, Eq)]
pub struct AssetRequest {
    pub(super) machine: String,
    /// The repository the file is in, as a path on that machine.
    pub(super) repo: String,
    /// The asset's URL with its repository named by its path on that machine.
    pub(super) url: String,
    /// The type the bytes are served as. This Trunk decides it from the file's name
    /// as it does for a file here, and what the server calls them is not read.
    pub(super) mime: &'static str,
}

impl AssetRequest {
    /// What the asset URL `url` asks for when it names a repository on another
    /// machine. `None` when it names one on this machine, or is no asset URL.
    #[must_use]
    pub fn of(url: &str) -> Option<Self> {
        let asset = Asset::parse(url).ok()?;
        let name = Name::parse(asset.repo.as_str())?;
        let (machine, repo) = (name.machine.to_owned(), name.path.to_owned());
        let there = Asset {
            repo: repo.as_str().into(),
            ..asset
        };

        Some(Self {
            machine,
            repo,
            url: there.url(),
            mime: there.mime(),
        })
    }
}

#[cfg(test)]
mod tests;
