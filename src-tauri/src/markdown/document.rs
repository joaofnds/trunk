use comrak::nodes::{AstNode, NodeValue};
use percent_encoding::percent_decode_str;
use trunk_git::git_path::GitPath;
use trunk_git::rev_spec::RevSpec;

use crate::asset::Asset;
use crate::repo_path::RepoPath;

#[derive(Clone, Copy)]
pub(super) struct Document<'a> {
    pub(super) repo: &'a RepoPath,
    pub(super) path: &'a GitPath,
    pub(super) rev: &'a RevSpec,
}

impl Document<'_> {
    pub(super) fn address_images<'n>(&self, root: &'n AstNode<'n>) {
        for node in root.descendants() {
            if let NodeValue::Image(link) = &mut node.data.borrow_mut().value
                && let Some(address) = self.image_address(&link.url)
            {
                link.url = address;
            }
        }
    }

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

    pub(super) fn path_of(&self, url: &str) -> GitPath {
        let address = url
            .split_once(['?', '#'])
            .map_or(url, |(address, _)| address);
        let named: Vec<u8> = percent_decode_str(address).collect();
        let mut parts = if named.starts_with(b"/") {
            Vec::new()
        } else {
            self.folders()
        };

        for segment in named.split(is_slash) {
            match segment {
                b"" | b"." => {}
                b".." => {
                    parts.pop();
                }
                other => parts.push(other),
            }
        }

        parts.join(&b'/').into()
    }

    fn folders(&self) -> Vec<&[u8]> {
        let mut names: Vec<_> = self.path.as_bytes().split(is_slash).collect();
        names.pop();

        names
    }
}

const fn is_slash(byte: &u8) -> bool {
    *byte == b'/'
}

pub(super) fn has_url_scheme(url: &str) -> bool {
    let mut chars = url.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }

    for character in chars {
        if character == ':' {
            return true;
        }

        if !(character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')) {
            return false;
        }
    }

    false
}
