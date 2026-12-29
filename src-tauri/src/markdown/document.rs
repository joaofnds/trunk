use comrak::nodes::{AstNode, NodeValue};
use percent_encoding::percent_decode_str;
use trunk_git::rev_spec::RevSpec;

use crate::asset::Asset;
use crate::repo_path::RepoPath;

#[derive(Clone, Copy)]
pub(super) struct Document<'a> {
    pub(super) repo: &'a RepoPath,
    pub(super) path: &'a str,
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

    pub(super) fn path_of(&self, url: &str) -> String {
        let folder = self.path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let address = url
            .split_once(['?', '#'])
            .map_or(url, |(address, _)| address);
        let named = percent_decode_str(address).decode_utf8_lossy();
        let combined = named
            .strip_prefix('/')
            .map_or_else(|| format!("{folder}/{named}"), str::to_owned);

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
