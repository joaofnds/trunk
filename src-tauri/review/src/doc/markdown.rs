use std::fmt::Write;

/// Longest run of consecutive backticks in `s`. Linear byte-scan — counter
/// resets on any non-backtick byte (including newlines), so two separate
/// `` ``` `` runs split by a newline do NOT compose into a longer run.
/// Shared by `fence_length` (`CommonMark` §4.5, block fences) and `inline_code`
/// (`CommonMark` §6.1, inline spans) — both need the same quantity to size a
/// delimiter that can't be broken out of by the content it wraps.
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

/// Fence length is `max(3, longest_contiguous_backtick_run + 1)`.
/// `CommonMark` §4.5 requires the opening fence be strictly longer than any
/// inner backtick run.
pub(super) fn fence_length(body: &str) -> usize {
    std::cmp::max(3, longest_backtick_run(body) + 1)
}

/// Extension → markdown fence language tag for `Source::FullFile`
/// excerpts. Hand-rolled, with no syntect call: these are markdown fence
/// tags, not syntect syntax lookups.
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

/// Inline-code guard: wraps `s` in backticks sized to survive any backtick
/// run already inside it, padding with a space when `s` itself starts or ends
/// with a backtick (`CommonMark` §6.1). Used for values interpolated into the
/// header prose (e.g. the repo root path) that `emit_fence`'s block-fence
/// sizing does not cover.
pub(super) fn inline_code(s: &str) -> String {
    let delim = "`".repeat(longest_backtick_run(s) + 1);
    if s.starts_with('`') || s.ends_with('`') {
        format!("{delim} {s} {delim}")
    } else {
        format!("{delim}{s}{delim}")
    }
}

/// Neutralizes control characters in any reviewer-facing line an agent reads
/// as structure.
///
/// A git tree-entry name may legally contain a literal `\n`
/// (tree entries are NUL-delimited, not newline-delimited), so a crafted
/// `file_path` spliced unescaped into a heading line could forge a fake
/// heading, and into the CLI's one-line-per-thread index could forge a whole
/// thread. Replacing `\n`/`\r` with a space keeps the text on one line
/// without hiding the reviewer's data.
#[must_use]
pub fn sanitize_heading_text(s: &str) -> String {
    s.chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect()
}

/// Emit a fenced code block — fence length scales to the body's longest
/// backtick run. `info` is the language tag (or "diff" for Diff
/// sources, "text" fallback for `FullFile`).
pub(super) fn emit_fence(out: &mut String, body: &str, info: &str) {
    let n = fence_length(body);
    let fence: String = "`".repeat(n);
    let _ = writeln!(out, "{fence}{info}");
    out.push_str(body);
    if !body.ends_with('\n') {
        out.push('\n');
    }
    let _ = writeln!(out, "{fence}");
    let _ = writeln!(out);
}

/// Neutralizes ATX-heading-opening `#` runs at the start of any line, so a
/// reply body can never forge a document heading the same way a crafted
/// `file_path` could (see `sanitize_heading_text`). Reply text is spliced
/// verbatim into the generated review doc, which is handed unwrapped to an AI
/// agent as its entire prompt, so a line like `#### [id] path:L1-L1 (oid, after):
/// open` inside a reply would otherwise render as real document structure,
/// followed by its own `**Reviewer:**` line to fill it in. A backslash
/// before the run escapes it per `CommonMark` backslash-escape rules without
/// altering the visible text.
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
