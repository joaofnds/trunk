use std::path::Path;

pub(super) fn tag_on(bare: &Path, tag: &str) -> Option<git2::Oid> {
    git2::Repository::open(bare)
        .unwrap()
        .find_reference(&format!("refs/tags/{tag}"))
        .ok()
        .and_then(|reference| reference.target())
}
