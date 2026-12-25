use git2::Reference;

use crate::error::TrunkError;
use crate::graph_layout::{RefLabel, RefType};
use crate::oid_map::OidMap;
use crate::stash::Stash;

/// The branches, tags and `stashes` at each commit. `head` is what HEAD names, compared by
/// name since other branches may be at its commit too.
///
/// # Errors
///
/// Returns the git error when the repository's refs will not list.
pub(crate) fn build_ref_map(
    repo: &git2::Repository,
    head: Option<&Reference<'_>>,
    stashes: &[Stash],
) -> Result<OidMap<Vec<RefLabel>>, TrunkError> {
    let mut map: OidMap<Vec<RefLabel>> = OidMap::default();

    for reference in repo.references()? {
        let reference = reference?;
        let Some(raw_oid) = reference.target() else {
            continue;
        };

        let ref_type = if reference.is_branch() && !reference.is_remote() {
            RefType::LocalBranch
        } else if reference.is_remote() {
            RefType::RemoteBranch
        } else if reference.is_tag() {
            RefType::Tag
        } else {
            continue;
        };

        let oid = if matches!(ref_type, RefType::Tag) {
            reference.peel_to_commit().map_or(raw_oid, |c| c.id())
        } else {
            raw_oid
        };

        let name = String::from_utf8_lossy(reference.name_bytes()).into_owned();
        let short_name = String::from_utf8_lossy(reference.shorthand_bytes()).into_owned();
        let is_head = matches!(ref_type, RefType::LocalBranch)
            && head.is_some_and(|head| head.name_bytes() == reference.name_bytes());

        map.entry(oid).or_default().push(RefLabel {
            name,
            short_name,
            ref_type,
            is_head,
            color_index: 0,
        });
    }

    for stash in stashes {
        map.entry(stash.oid.oid()).or_default().push(RefLabel {
            name: stash.message.clone(),
            short_name: "stash".to_owned(),
            ref_type: RefType::Stash,
            is_head: false,
            color_index: 0,
        });
    }

    Ok(map)
}

#[cfg(test)]
mod tests;
