use std::path::Path;

use git2::{AttrCheckFlags, AttrValue, Repository};

use crate::error::TrunkError;
use crate::line_origin::Version;
use crate::working_tree_file::is_binary;

/// Binary by the rule the diff views follow, decided once for every version in the
/// chain: a set `diff` attribute forces text, an unset one (`-diff`, `binary`) forces
/// binary, a named driver's `binary` setting decides, and otherwise libgit2's content
/// check on any version does.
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

/// A named diff driver's `diff.<name>.binary`, which libgit2's driver lookup reads
/// before it falls back to checking content. Like libgit2's
/// `git_config__get_bool_force`, a value that is missing or not a boolean, `auto`
/// among them, leaves the content check to decide.
fn driver_binary(repo: &Repository, driver: &str) -> Result<Option<bool>, TrunkError> {
    Ok(repo
        .config()?
        .get_bool(&format!("diff.{driver}.binary"))
        .ok())
}

/// libgit2's content check on every version: a NUL in the first 8000 bytes, the
/// probe `git_diff_driver_content_is_binary` makes and [`is_binary`] ports.
fn any_version_has_a_nul(version: &Version) -> bool {
    version.any(&is_binary)
}

#[cfg(test)]
mod tests;
