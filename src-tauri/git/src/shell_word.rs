use std::path::Path;

/// `path` as one word of a shell command, quoted only when it holds a character the shell
/// could read as its own.
#[must_use]
pub fn shell_word(path: &Path) -> String {
    let text = path.display().to_string();
    let safe = |c: char| c.is_ascii_alphanumeric() || "/._-+:@%,=".contains(c);

    if !text.is_empty() && text.chars().all(safe) {
        return text;
    }

    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests;
