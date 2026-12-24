//! Comparing images by what they show rather than which revision rendered them.

use crate::asset;

/// Blank the `rev` value, and the directory half of the `path` value, of every
/// `trunk-asset://` URL in a fragment, so the two sides of a diff compare an
/// image by what it points at rather than by which revision rendered it or
/// which directory the document sat in.
///
/// The directory goes because a renamed file resolves its relative images
/// against the path it had at each rev, so a document moved between
/// directories renders one untouched image as two different URLs. Only the
/// segments before the last `%2F` are dropped: two genuinely different images
/// still differ by their file name, which is the invariant
/// `strip_asset_rev_blanks_only_the_rev_and_leaves_other_text` pins.
///
/// The match is anchored on the whole prefix [`asset::Asset::url`] writes, up to
/// and including `rev=`, because `rev=` on its own is ordinary prose in a Git
/// tool's documentation (`--rev=main`, `prev=`). Matching it loose made a real
/// edit compare equal and put an unmarked row on screen.
pub(crate) fn strip_asset_rev(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(asset::URL_START) {
        out.push_str(&rest[..at]);
        let url = &rest[at..at + url_end(&rest[at..])];
        rest = &rest[at + url.len()..];

        let blanked = Param::Rev.blanked_in(url);
        let url = blanked.as_deref().unwrap_or(url);
        let named = Param::Path.blanked_in(url);

        out.push_str(named.as_deref().unwrap_or(url));
    }
    out.push_str(rest);

    out
}

/// Where a URL stops: the attribute quote, the tag end, or whitespace. A
/// query param separator does not end the URL, only the value before it.
fn url_end(text: &str) -> usize {
    text.find(|c: char| c == '"' || c == '\'' || c == '>' || c.is_whitespace())
        .unwrap_or(text.len())
}

#[derive(Clone, Copy)]
enum Param {
    Rev,
    Path,
}

impl Param {
    const fn name(self) -> &'static str {
        match self {
            Self::Rev => "rev",
            Self::Path => "path",
        }
    }

    /// The end of `value` that says what the image shows.
    fn kept(self, value: &str) -> &str {
        match self {
            Self::Rev => "",
            Self::Path => value.rsplit("%2F").next().unwrap_or(value),
        }
    }

    /// `url` with this param's value cut to what is kept of it, or `None` where it
    /// holds no such param. `&` is `&amp;` once the URL is an HTML attribute, so both
    /// are accepted.
    fn blanked_in(self, url: &str) -> Option<String> {
        let name = self.name();
        let value_at = [format!("&amp;{name}="), format!("&{name}=")]
            .iter()
            .find_map(|separator| Some(url.find(separator)? + separator.len()))?;
        let (before, rest) = url.split_at(value_at);
        let (value, after) = rest.split_at(rest.find('&').unwrap_or(rest.len()));

        Some(format!("{before}{}{after}", self.kept(value)))
    }
}
