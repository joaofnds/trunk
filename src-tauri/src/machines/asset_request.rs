use super::Name;
use crate::asset::Asset;

#[derive(Debug, PartialEq, Eq)]
pub struct AssetRequest {
    pub(super) machine: String,
    /// The repository the file is in, as a path on that machine.
    pub(super) repo: String,
    /// The asset's URL with its repository named by its path on that machine.
    pub(super) url: String,
    /// This Trunk decides it from the file's name as it does for a file here, and what the
    /// server calls the bytes is not read.
    pub(super) mime: &'static str,
}

impl AssetRequest {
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
