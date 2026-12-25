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

/// `text` with nothing in it that would change the document around it, since the document
/// is the whole prompt of an agent and a comment could otherwise forge a heading or take
/// the comments after it into its code.
///
/// A line that would open a heading is escaped, and a fence left open is closed. A hash in
/// a code block opens none, and an escape would show there.
pub(super) fn confined(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<OpenFence> = None;
    for line in text.split_inclusive('\n') {
        let in_code = fence
            .as_ref()
            .is_some_and(|open| indent_of(line) >= open.indent);
        if !in_code && opens_heading(line) {
            let (indent, heading) = line.split_at(indent_of(line));
            let _ = write!(out, "{indent}\\{heading}");
        } else {
            out.push_str(line);
        }

        fence = match fence {
            None => OpenFence::opened_by(line),
            Some(open) if open.is_closed_by(line) => None,
            still_open => still_open,
        };
    }

    if let Some(open) = fence {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        let _ = writeln!(out, "{}", open.closing());
    }

    out
}

/// The most spaces a heading or a fence may stand behind (`CommonMark` §4.2 and §4.5).
const MAX_INDENT: usize = 3;

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn opens_heading(line: &str) -> bool {
    let indent = indent_of(line);

    indent <= MAX_INDENT && line[indent..].starts_with('#')
}

struct OpenFence {
    indent: usize,
    mark: char,
    length: usize,
}

impl OpenFence {
    fn opened_by(line: &str) -> Option<Self> {
        let indent = indent_of(line);
        let fence = &line[indent..];
        let mark = fence.chars().next()?;
        let info = fence.trim_start_matches(mark);
        let length = fence.len() - info.len();
        let opens = matches!(mark, '`' | '~')
            && indent <= MAX_INDENT
            && length >= 3
            && !(mark == '`' && info.contains('`'));

        opens.then_some(Self {
            indent,
            mark,
            length,
        })
    }

    fn is_closed_by(&self, line: &str) -> bool {
        let fence = line.trim();

        indent_of(line) <= MAX_INDENT
            && fence.len() >= self.length
            && fence.chars().all(|mark| mark == self.mark)
    }

    fn closing(&self) -> String {
        let indent = " ".repeat(self.indent);
        let fence = self.mark.to_string().repeat(self.length);

        format!("{indent}{fence}")
    }
}

#[cfg(test)]
mod tests;
