use std::path::Path;

use serde::Deserialize;

use super::FILE;
use crate::machines;

/// The recent repositories in the preferences in the data folder `data`. Preferences
/// that are missing or unreadable list none, and are left as they are, as the Trunk
/// that keeps them sets them aside itself.
pub(crate) fn recent_repositories(data: &Path) -> Vec<String> {
    let Ok(kept) = std::fs::read(data.join(FILE)) else {
        return Vec::new();
    };
    let Ok(preferences) = serde_json::from_slice::<Preferences>(&kept) else {
        return Vec::new();
    };

    preferences
        .recent_repos
        .into_iter()
        .filter_map(|entry| serde_json::from_value::<Recent>(entry).ok())
        .map(|recent| recent.path)
        .filter(|path| machines::Name::parse(path).is_none())
        .collect()
}

/// What this side reads of the preferences file.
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
