use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;
use trunk_git::error::TrunkError;

use super::FILE;
use crate::machines;

/// The recent repositories in the preferences in the data folder `data`. Preferences
/// that are missing or damaged list none, and are left as they are, as the Trunk
/// that keeps them sets them aside itself.
pub(crate) fn recent_repositories(data: &Path) -> Result<Vec<String>, TrunkError> {
    let kept = match std::fs::read(data.join(FILE)) {
        Ok(kept) => kept,
        Err(absent) if absent.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };

    let Ok(preferences) = serde_json::from_slice::<Preferences>(&kept) else {
        return Ok(Vec::new());
    };

    Ok(preferences
        .recent_repos
        .into_iter()
        .filter_map(|entry| serde_json::from_value::<Recent>(entry).ok())
        .map(|recent| recent.path)
        .filter(|path| machines::Name::parse(path).is_none())
        .collect())
}

#[derive(Deserialize)]
struct Preferences {
    #[serde(default)]
    recent_repos: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Recent {
    path: String,
}

#[cfg(test)]
mod tests;
