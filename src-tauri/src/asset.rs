//! The frontend writes these URLs too, in `src/lib/diff/binary-file.ts`.

mod read;

use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

use percent_encoding::{
    AsciiSet, NON_ALPHANUMERIC, PercentDecode, PercentEncode, percent_decode_str, percent_encode,
    utf8_percent_encode,
};
pub(crate) use read::read;
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::GitPath;
use trunk_git::rev_spec::RevSpec;

use crate::repo_path::RepoPath;

pub(crate) const URL_START: &str = "trunk-asset://asset/?repo=";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Asset {
    pub repo: RepoPath,
    pub rev: RevSpec,
    pub path: GitPath,
}

impl Asset {
    pub(crate) fn parse(uri: &str) -> Result<Self, TrunkError> {
        let url = tauri::Url::parse(uri)
            .map_err(|error| TrunkError::new(Code::BadUri, error.to_string()))?;
        let (mut repo, mut rev_token, mut path) = (None, None, None);
        for (name, value) in url.query().into_iter().flat_map(fields) {
            match name {
                "repo" => repo = Some(RepoPath::from(value.decode_utf8_lossy().into_owned())),
                "rev" => rev_token = Some(value.decode_utf8_lossy().into_owned()),
                "path" => path = Some(GitPath::from(value.collect::<Vec<_>>())),
                _ => {}
            }
        }
        let repo = repo.ok_or_else(|| TrunkError::new(Code::BadUri, "missing repo"))?;
        let rev = RevSpec::from_url_token(
            &rev_token.ok_or_else(|| TrunkError::new(Code::BadUri, "missing rev"))?,
        )?;
        let path = path.ok_or_else(|| TrunkError::new(Code::BadUri, "missing path"))?;

        Ok(Self { repo, rev, path })
    }

    #[must_use]
    pub(crate) fn url(&self) -> String {
        format!(
            "{URL_START}{}&rev={}&path={}",
            encoded(self.repo.as_str()),
            encoded(&self.rev.to_url_token()),
            percent_encode(self.path.as_bytes(), ENCODED)
        )
    }

    #[must_use]
    pub(crate) fn mime(&self) -> &'static str {
        mime_for_ext(&self.path.to_string())
    }
}

/// `Url::query_pairs` replaces the bytes that are not UTF-8, which a path may hold.
fn fields(query: &str) -> impl Iterator<Item = (&str, PercentDecode<'_>)> {
    query
        .split('&')
        .filter_map(|field| field.split_once('='))
        .map(|(name, value)| (name, percent_decode_str(value)))
}

fn encoded(value: &str) -> PercentEncode<'_> {
    utf8_percent_encode(value, ENCODED)
}

/// All but the characters RFC 3986 leaves as they are anywhere in a URL.
const ENCODED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

static IMAGE_TYPES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../src/lib/diff/image-types.json"))
        .expect("the image type table is a JSON object of strings")
});

fn mime_for_ext(shown_path: &str) -> &'static str {
    Path::new(shown_path)
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(|ext| IMAGE_TYPES.get(&ext.to_ascii_lowercase()))
        .map_or("application/octet-stream", String::as_str)
}

#[cfg(test)]
mod tests;
