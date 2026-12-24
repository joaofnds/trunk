use git2::{Direction, Oid, Refspec, Remote};

use super::{fetch_error, unsupported};
use crate::error::TrunkError;

/// The remote as the user's configuration names it, with its refspecs. The one a fetch
/// downloads through can have another address and neither a name nor refspecs.
pub(super) struct Configured<'repo>(pub(super) Remote<'repo>);

impl Configured<'_> {
    /// The refspecs to download by, and whether any is not as the user wrote it.
    pub(super) fn effective_refspecs(&self) -> Result<(Vec<String>, bool), TrunkError> {
        let mut adjusted = false;
        let mut specs = Vec::new();
        for spec in &self.0.fetch_refspecs().map_err(fetch_error)? {
            let spec = spec
                .map_err(fetch_error)?
                .ok_or_else(|| unsupported("fetch refspec is not UTF-8"))?;
            let outside_heads_and_tags = spec.split_once(':').is_some_and(|(_, destination)| {
                !destination.is_empty()
                    && !destination.starts_with("refs/heads/")
                    && !destination.starts_with("refs/tags/")
            });
            if !spec.starts_with('+') && outside_heads_and_tags {
                // Git allows non-fast-forward updates outside heads and tags.
                // libgit2 otherwise silently skips them; preserve Git's rule.
                adjusted = true;
                specs.push(format!("+{spec}"));
            } else {
                specs.push(spec.into());
            }
        }

        Ok((specs, adjusted))
    }

    pub(super) fn fetch_specs(&self) -> impl Iterator<Item = Refspec<'_>> {
        self.0
            .refspecs()
            .filter(|spec| spec.direction() == Direction::Fetch)
    }

    pub(super) fn fetches_an_object_id(&self) -> bool {
        self.fetch_specs()
            .any(|spec| spec.src().is_ok_and(|source| Oid::from_str(source).is_ok()))
    }

    pub(super) fn replaces_the_same_tag(&self, tag: &str) -> bool {
        self.fetch_specs().any(|spec| {
            spec.is_force()
                && spec.src_matches(tag)
                && spec
                    .transform(tag)
                    .is_ok_and(|destination| destination.as_str().is_ok_and(|name| name == tag))
        })
    }
}
