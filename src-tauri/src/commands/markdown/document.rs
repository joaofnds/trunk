use std::path::Path;

use comrak::nodes::{AstNode, NodeValue};
use trunk_git::blob_reader::RevSpec;

use crate::asset::Asset;
use crate::repo_path::RepoPath;

/// A Markdown file at a revision, which its images are addressed from.
#[derive(Clone, Copy)]
pub(super) struct Document<'a> {
    pub(super) repo: &'a RepoPath,
    pub(super) path: &'a str,
    pub(super) rev: &'a RevSpec,
}

impl Document<'_> {
    /// Point every local image under `root` at its address, before any part of the tree
    /// is formatted.
    pub(super) fn address_images<'n>(&self, root: &'n AstNode<'n>) {
        for node in root.descendants() {
            if let NodeValue::Image(link) = &mut node.data.borrow_mut().value
                && let Some(address) = self.image_address(&link.url)
            {
                link.url = address;
            }
        }
    }

    /// The `trunk-asset://` address of the image the document names as `url`, or
    /// `None` for one that is remote or an anchor, which keeps its own.
    pub(super) fn image_address(&self, url: &str) -> Option<String> {
        if url.is_empty() || url.starts_with('#') || has_url_scheme(url) {
            return None;
        }

        let asset = Asset {
            repo: self.repo.clone(),
            rev: self.rev.clone(),
            path: self.path_of(url),
        };

        Some(asset.url())
    }

    /// The path from the repository root of the file the document names as `url`. A
    /// leading `/` starts at the root, and anything else beside the document.
    pub(super) fn path_of(&self, url: &str) -> String {
        let folder = Path::new(self.path)
            .parent()
            .map(|folder| folder.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let combined = url
            .strip_prefix('/')
            .map_or_else(|| format!("{folder}/{url}"), str::to_owned);

        let mut parts: Vec<&str> = Vec::new();
        for segment in combined.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                other => parts.push(other),
            }
        }

        parts.join("/")
    }
}

/// True if `url` begins with a URI scheme (`scheme:`), per RFC 3986.
pub(super) fn has_url_scheme(url: &str) -> bool {
    let mut chars = url.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    for c in chars {
        if c == ':' {
            return true;
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
            return false;
        }
    }

    false
}
