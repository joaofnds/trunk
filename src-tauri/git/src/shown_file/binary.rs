use std::path::Path;

use git2::{AttrCheckFlags, AttrValue, Repository};

use crate::error::TrunkError;
use crate::line_origin::Version;
use crate::working_tree_file::is_binary;

/// Decided once for every version in the chain, by the rule the diff views follow.
pub(super) fn is_binary_in_the_views(
    repo: &Repository,
    path: &str,
    version: &Version,
) -> Result<bool, TrunkError> {
    let attribute = repo.get_attr(Path::new(path), "diff", AttrCheckFlags::FILE_THEN_INDEX)?;

    Ok(match AttrValue::from_string(attribute) {
        AttrValue::False => true,
        AttrValue::True => false,
        AttrValue::String(driver) => {
            driver_binary(repo, driver)?.unwrap_or_else(|| any_version_has_a_nul(version))
        }
        AttrValue::Bytes(_) | AttrValue::Unspecified => any_version_has_a_nul(version),
    })
}

/// Like libgit2's `git_config__get_bool_force`, a value that is missing or not a boolean,
/// `auto` among them, leaves the content check to decide.
fn driver_binary(repo: &Repository, driver: &str) -> Result<Option<bool>, TrunkError> {
    Ok(repo
        .config()?
        .get_bool(&format!("diff.{driver}.binary"))
        .ok())
}

/// The probe `git_diff_driver_content_is_binary` makes: a NUL in the first 8000 bytes.
fn any_version_has_a_nul(version: &Version) -> bool {
    version.any(&is_binary)
}

#[cfg(test)]
mod tests;
