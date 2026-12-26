use std::borrow::Cow;

use trunk_git::git_path::GitPath;

/// `path` as text, with a replacement character where its bytes are not UTF-8.
pub(crate) fn shown_path(path: &GitPath) -> Cow<'_, str> {
    String::from_utf8_lossy(path.as_bytes())
}

#[cfg(test)]
mod tests;
