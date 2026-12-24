//! The frontend writes these URLs too, in `src/lib/diff/binary-file.ts`.

mod read;

use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;
use std::sync::LazyLock;

pub(crate) use read::read;
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::{Code, TrunkError};

pub(crate) const URL_START: &str = "trunk-asset://asset/?repo=";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Asset {
    pub repo: String,
    pub rev: RevSpec,
    pub path: String,
}

impl Asset {
    /// # Errors
    ///
    /// Returns `bad_uri` when the URL does not parse or omits a parameter, and
    /// `invalid_rev` or `invalid_oid` when its `rev` is not a revision token.
    pub(crate) fn parse(uri: &str) -> Result<Self, TrunkError> {
        let url =
            tauri::Url::parse(uri).map_err(|e| TrunkError::new(Code::BadUri, e.to_string()))?;
        let (mut repo, mut rev_tok, mut path) = (None, None, None);
        for (k, v) in url.query_pairs() {
            match k.as_ref() {
                "repo" => repo = Some(v.into_owned()),
                "rev" => rev_tok = Some(v.into_owned()),
                "path" => path = Some(v.into_owned()),
                _ => {}
            }
        }
        let repo = repo.ok_or_else(|| TrunkError::new(Code::BadUri, "missing repo"))?;
        let rev = RevSpec::from_url_token(
            &rev_tok.ok_or_else(|| TrunkError::new(Code::BadUri, "missing rev"))?,
        )?;
        let path = path.ok_or_else(|| TrunkError::new(Code::BadUri, "missing path"))?;

        Ok(Self { repo, rev, path })
    }

    #[must_use]
    pub(crate) fn url(&self) -> String {
        format!(
            "{URL_START}{}&rev={}&path={}",
            pct_encode(&self.repo),
            pct_encode(&self.rev.to_url_token()),
            pct_encode(&self.path)
        )
    }

    #[must_use]
    pub(crate) fn mime(&self) -> &'static str {
        mime_for_ext(&self.path)
    }
}

/// Space becomes `%20`, never `+`, so `Url::query_pairs` decodes it back exactly.
fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char);
            }
            _ => write!(out, "%{b:02X}").expect("writing to a String cannot fail"),
        }
    }
    out
}

/// Shared with the frontend, which offers an image view only for these.
static IMAGE_TYPES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../src/lib/image-types.json"))
        .expect("the image type table is a JSON object of strings")
});

fn mime_for_ext(path: &str) -> &'static str {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .and_then(|ext| IMAGE_TYPES.get(&ext.to_ascii_lowercase()))
        .map_or("application/octet-stream", String::as_str)
}

#[cfg(test)]
mod tests;
