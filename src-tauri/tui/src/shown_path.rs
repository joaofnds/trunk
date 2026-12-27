use std::borrow::Cow;

use trunk_git::git_path::GitPath;

/// With a replacement character where the path's bytes are not UTF-8.
pub(crate) fn shown_path(path: &GitPath) -> Cow<'_, str> {
    String::from_utf8_lossy(path.as_bytes())
}

#[cfg(test)]
mod tests;
