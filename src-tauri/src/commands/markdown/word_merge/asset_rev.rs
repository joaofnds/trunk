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
/// The match is anchored on the whole prefix `build_image_rewrite` emits, up to
/// and including `rev=`, because `rev=` on its own is ordinary prose in a Git
/// tool's documentation (`--rev=main`, `prev=`). Matching it loose made a real
/// edit compare equal and put an unmarked row on screen.
pub(crate) fn strip_asset_rev(text: &str) -> String {
    /// Where a URL stops: the attribute quote, the tag end, or whitespace. A
    /// query param separator does not end the URL, only the value before it.
    fn url_end(s: &str) -> usize {
        s.find(|c: char| c == '"' || c == '\'' || c == '>' || c.is_whitespace())
            .unwrap_or(s.len())
    }

    /// Rewrite one param's value in place, keeping the tail `keep` returns.
    /// `&` is `&amp;` once the URL is an HTML attribute, so accept both.
    fn rewrite_param(url: &str, name: &str, keep: impl Fn(&str) -> usize) -> Option<String> {
        for sep in [format!("&amp;{name}="), format!("&{name}=")] {
            let Some(at) = url.find(&sep) else {
                continue;
            };
            let value_at = at + sep.len();
            let value_len = url[value_at..].find('&').unwrap_or(url.len() - value_at);
            let value = &url[value_at..value_at + value_len];

            return Some(format!(
                "{}{}{}",
                &url[..value_at],
                &value[keep(value)..],
                &url[value_at + value_len..]
            ));
        }

        None
    }

    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(asset::URL_START) {
        out.push_str(&rest[..at]);
        let url = &rest[at..at + url_end(&rest[at..])];
        rest = &rest[at + url.len()..];

        let blanked = rewrite_param(url, "rev", str::len);
        let url = blanked.as_deref().unwrap_or(url);
        // The path's directory is everything up to the last encoded separator.
        let named = rewrite_param(url, "path", |value| {
            value.rfind("%2F").map_or(0, |slash| slash + "%2F".len())
        });

        out.push_str(named.as_deref().unwrap_or(url));
    }
    out.push_str(rest);

    out
}
