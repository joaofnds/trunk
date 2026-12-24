//! The working tree's text in the form Git stores it.
//!
//! The bytes go through libgit2's clean filters, for line endings and `ident`, the
//! step libgit2's diff applies before it compares a working-tree file. git2 cleans
//! only on the way to writing an object, so this goes to `filter_list`.

use std::ops::Range;
use std::path::Path;

use git2::{AttrCheckFlags, AttrValue, Repository};

use crate::error::TrunkError;
use crate::filter_list::{ALLOW_UNSAFE, FilterList};
use crate::line_origin::Refusal;

/// `raw`, the bytes of the working-tree file at `path`, as Git would store them, or
/// why libgit2 cannot clean them as the user's git does.
///
/// # Errors
///
/// When the attributes cannot be read, or libgit2 cannot load the path's filters or a
/// filter fails.
pub fn cleaned(
    repo: &Repository,
    path: &str,
    raw: &[u8],
) -> Result<Result<Vec<u8>, Refusal>, TrunkError> {
    let file = Path::new(path);
    if names_a_value(repo, file, "filter")? {
        return Ok(Err(Refusal::FilterDriver));
    }
    if names_a_value(repo, file, "working-tree-encoding")? {
        return Ok(Err(Refusal::WorkingTreeEncoding));
    }
    let text = FilterList::load(repo, path, ALLOW_UNSAFE)?.apply(raw)?;
    if is_set(repo, file, "ident")? && (Cleaned { raw, text: &text }).ident_differs_from_gits() {
        return Ok(Err(Refusal::IdentCleanedDifferently));
    }
    Ok(Ok(text))
}

/// Whether only the user's git can turn the file at `path` into what a commit stores,
/// through a filter driver or from another encoding.
pub(crate) fn needs_users_git(repo: &Repository, path: &Path) -> Result<bool, TrunkError> {
    Ok(names_a_value(repo, path, "filter")? || names_a_value(repo, path, "working-tree-encoding")?)
}

/// What libgit2's filters made of a file's `raw` bytes.
struct Cleaned<'a> {
    raw: &'a [u8],
    text: &'a [u8],
}

impl Cleaned<'_> {
    /// Whether libgit2's `ident` clean differs from git's. libgit2 may collapse a span
    /// git keeps, which only the port of its search can tell. It may also leave a span
    /// git collapses, through a branch the port lacks, such as its skipping a file it
    /// guesses is binary, so that side reads libgit2's own output.
    fn ident_differs_from_gits(&self) -> bool {
        let git_collapses = git_ident_spans(self.raw);
        libgit2_ident_spans(self.raw)
            .iter()
            .any(|span| !git_collapses.contains(span))
            || !git_ident_spans(self.text).is_empty()
    }
}

/// Read as libgit2's filters read attributes, from the working tree, then the index.
fn attribute<'r>(
    repo: &'r Repository,
    path: &Path,
    name: &str,
) -> Result<AttrValue<'r>, TrunkError> {
    let value = repo.get_attr(path, name, AttrCheckFlags::FILE_THEN_INDEX)?;
    Ok(AttrValue::from_string(value))
}

fn names_a_value(repo: &Repository, path: &Path, name: &str) -> Result<bool, TrunkError> {
    Ok(matches!(attribute(repo, path, name)?, AttrValue::String(_)))
}

fn is_set(repo: &Repository, path: &Path, name: &str) -> Result<bool, TrunkError> {
    Ok(matches!(attribute(repo, path, name)?, AttrValue::True))
}

/// The span libgit2's `ident` clean collapses to `$Id$`, ported from
/// `ident_find_id` in libgit2's `src/libgit2/ident.c`: the first `$Id` through the
/// next `$` anywhere after it, newlines included. A span that already reads `$Id$`
/// changes nothing and is left out.
fn libgit2_ident_spans(text: &[u8]) -> Vec<Range<usize>> {
    let end = text.len();
    let mut start = 0;
    let mut len = end;
    let mut found = None;
    while len > 3 {
        let Some(dollar) = position(&text[start..start + len], b'$').map(|at| start + at) else {
            return Vec::new();
        };
        found = Some(dollar);
        let remaining = end - dollar - 1;
        if remaining < 3 {
            return Vec::new();
        }
        start = dollar + 1;
        len = remaining;
        if text[start] == b'I' && text[start + 1] == b'd' {
            break;
        }
    }
    let Some(id_start) = found.filter(|_| len >= 3) else {
        return Vec::new();
    };
    let Some(close) = position(&text[start + 2..start + len], b'$') else {
        return Vec::new();
    };
    changing(
        text,
        std::iter::once(id_start..start + 2 + close + 1).collect(),
    )
}

/// The spans git's `ident` clean collapses to `$Id$`, ported from `ident_to_git` in
/// git's `convert.c`: every `$Id:` whose closing `$` is on the same line.
fn git_ident_spans(text: &[u8]) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(dollar) = position(&text[at..], b'$').map(|offset| at + offset) {
        at = dollar + 1;
        let rest = &text[at..];
        if rest.len() <= 3 || !rest.starts_with(b"Id:") {
            continue;
        }
        let Some(close) = position(&rest[3..], b'$') else {
            break;
        };
        if rest[3..3 + close].contains(&b'\n') {
            continue;
        }
        let span_end = at + 3 + close + 1;
        spans.push(dollar..span_end);
        at = span_end;
    }
    changing(text, spans)
}

fn changing(text: &[u8], spans: Vec<Range<usize>>) -> Vec<Range<usize>> {
    spans
        .into_iter()
        .filter(|span| &text[span.clone()] != b"$Id$")
        .collect()
}

fn position(text: &[u8], byte: u8) -> Option<usize> {
    text.iter().position(|candidate| *candidate == byte)
}

#[cfg(test)]
mod tests;
