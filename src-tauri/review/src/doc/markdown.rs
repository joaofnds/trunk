use std::fmt::Write;

/// The delimiter around some code has to be longer than any run of backticks in it
/// (`CommonMark` §4.5 for a block, §6.1 for a span).
fn longest_backtick_run(s: &str) -> usize {
    let mut longest = 0usize;
    let mut current = 0usize;
    for b in s.as_bytes() {
        if *b == b'`' {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }

    longest
}

pub(super) fn fence_length(body: &str) -> usize {
    std::cmp::max(3, longest_backtick_run(body) + 1)
}

/// The language a fence names for a file.
pub(super) fn fence_language(file_path: &str) -> &'static str {
    let ext = std::path::Path::new(file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    match ext {
        "rs" => "rust",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "jsx",
        "svelte" => "svelte",
        "json" => "json",
        "md" | "markdown" => "markdown",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "css" => "css",
        "html" | "htm" => "html",
        "sh" | "bash" => "bash",
        "py" => "python",
        "go" => "go",
        _ => "text",
    }
}

/// `s` as inline code. A backtick at either end of it is set apart by a space.
pub(super) fn inline_code(s: &str) -> String {
    let delim = "`".repeat(longest_backtick_run(s) + 1);
    if s.starts_with('`') || s.ends_with('`') {
        format!("{delim} {s} {delim}")
    } else {
        format!("{delim}{s}{delim}")
    }
}

/// `s` on one line. The name of a file in a git tree may hold a newline, and could forge a
/// heading of the document or a line of the CLI's index.
#[must_use]
pub fn sanitize_heading_text(s: &str) -> String {
    s.chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect()
}

/// A fenced block of code, and what its opening fence says of it.
pub(super) struct Fence<'a> {
    pub(super) info: &'a str,
    pub(super) body: &'a str,
}

pub(super) fn emit_fence(out: &mut String, Fence { info, body }: Fence<'_>) {
    let fence = "`".repeat(fence_length(body));

    let _ = writeln!(out, "{fence}{info}");
    out.push_str(body);
    if !body.ends_with('\n') {
        out.push('\n');
    }
    let _ = writeln!(out, "{fence}\n");
}

/// `s` with every line that would open a heading escaped, since the document is the whole
/// prompt of an agent and a comment could otherwise forge one. What the text shows is the
/// same.
pub(super) fn neutralize_leading_hashes(s: &str) -> String {
    s.split('\n')
        .map(|line| {
            let indent = (line.len() - line.trim_start_matches(' ').len()).min(3);
            let (indent, rest) = line.split_at(indent);
            if rest.starts_with('#') {
                format!("{indent}\\{rest}")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
