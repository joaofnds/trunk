//! The URL the window reads a file of a repository by, at a revision.
//!
//! An image a rendered Markdown file refers to is written as one, and the
//! `trunk-asset://` protocol and `trunk serve` read one. The frontend writes them
//! too, in `src/lib/binary-file.ts`.

use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;
use std::sync::LazyLock;

use trunk_git::blob_reader::RevSpec;
use trunk_git::error::TrunkError;

/// How every asset URL begins, up to where the repository's name starts.
pub const URL_START: &str = "trunk-asset://asset/?repo=";

/// What an asset URL names: a file of a repository at a revision.
#[derive(Debug, PartialEq, Eq)]
pub struct Asset {
    /// The repository, as whoever wrote the URL names it.
    pub repo: String,
    pub rev: RevSpec,
    pub path: String,
}

impl Asset {
    /// Decode the URL into what it names. `Url::query_pairs` percent-decodes
    /// automatically.
    ///
    /// # Errors
    ///
    /// Returns `bad_uri` when the URL does not parse or omits a parameter, and
    /// `invalid_rev` when its `rev` is not a revision token.
    pub fn parse(uri: &str) -> Result<Self, TrunkError> {
        let url = tauri::Url::parse(uri).map_err(|e| TrunkError::new("bad_uri", e.to_string()))?;
        let (mut repo, mut rev_tok, mut path) = (None, None, None);
        for (k, v) in url.query_pairs() {
            match k.as_ref() {
                "repo" => repo = Some(v.into_owned()),
                "rev" => rev_tok = Some(v.into_owned()),
                "path" => path = Some(v.into_owned()),
                _ => {}
            }
        }
        let repo = repo.ok_or_else(|| TrunkError::new("bad_uri", "missing repo"))?;
        let rev = RevSpec::from_url_token(
            &rev_tok.ok_or_else(|| TrunkError::new("bad_uri", "missing rev"))?,
        )?;
        let path = path.ok_or_else(|| TrunkError::new("bad_uri", "missing path"))?;

        Ok(Self { repo, rev, path })
    }

    /// The URL that names it. Each of the three rides as a percent-encoded query
    /// value, so a path with spaces or slashes survives.
    #[must_use]
    pub fn url(&self) -> String {
        format!(
            "{URL_START}{}&rev={}&path={}",
            pct_encode(&self.repo),
            pct_encode(&self.rev.to_url_token()),
            pct_encode(&self.path)
        )
    }

    /// The type the file is served as: the image type its extension names, and
    /// for any other extension bytes the webview draws as nothing.
    #[must_use]
    pub fn mime(&self) -> &'static str {
        mime_for_ext(&self.path)
    }
}

/// Percent-encode a string for use as a URL query value (RFC 3986 unreserved
/// set preserved, everything else `%XX`). Space becomes `%20`, never `+`, so
/// `Url::query_pairs` decodes it back exactly.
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

/// The extensions the webview draws as images, shared with the frontend, which
/// offers an image view only for these.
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
mod tests {
    use super::*;

    #[test]
    fn an_asset_url_round_trips_spaces_and_slashes() {
        let asset = Asset {
            repo: "/Users/me/my repo".into(),
            rev: RevSpec::Head,
            path: "docs/a b/c.png".into(),
        };

        assert_eq!(Asset::parse(&asset.url()), Ok(asset));
    }

    #[test]
    fn an_asset_url_names_its_repository_its_revision_and_its_path() {
        let asset = Asset {
            repo: "tailnet://delta/r".into(),
            rev: RevSpec::Commit {
                oid: "abc123".into(),
            },
            path: "img/a b.png".into(),
        };

        assert_eq!(
            asset.url(),
            "trunk-asset://asset/?repo=tailnet%3A%2F%2Fdelta%2Fr&rev=commit-abc123&path=img%2Fa%20b.png"
        );
    }

    #[test]
    fn an_asset_is_read_from_every_url_the_frontend_writes() {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../src/lib/asset-url-cases.json")).unwrap();

        for case in cases {
            let expected: RevSpec = serde_json::from_value(case["rev"].clone()).unwrap();

            let Asset { repo, rev, path } = Asset::parse(case["url"].as_str().unwrap()).unwrap();

            assert_eq!(
                (repo.as_str(), rev, path.as_str()),
                (
                    case["repo"].as_str().unwrap(),
                    expected,
                    case["path"].as_str().unwrap()
                ),
            );
        }
    }

    #[test]
    fn mime_for_ext_maps_common_images() {
        assert_eq!(mime_for_ext("a/b.png"), "image/png");
        assert_eq!(mime_for_ext("x.JPG"), "image/jpeg");
        assert_eq!(mime_for_ext("s.svg"), "image/svg+xml");
        assert_eq!(mime_for_ext("scan.TIFF"), "image/tiff");
        assert_eq!(mime_for_ext("photo.heic"), "image/heic");
        assert_eq!(mime_for_ext("weird.xyz"), "application/octet-stream");
    }
}
