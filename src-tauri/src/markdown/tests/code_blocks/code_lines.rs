use crate::markdown::legibility::visible;

/// Each line of the code in a copy after a sign for its tint, and a fold's note in
/// brackets.
pub(super) fn code_lines(html: &str) -> Vec<String> {
    let (_, code) = html.split_once("<pre><code>").expect("a code block");
    let (code, _) = code.split_once("</code></pre>").expect("its end");

    code.lines()
        .map(code_line)
        .filter(|line| !line.is_empty())
        .collect()
}

fn code_line(line: &str) -> String {
    let line = line.strip_prefix("</span>").unwrap_or(line);
    if let Some(note) = line.strip_prefix("<span class=\"rendered-fold-note\">") {
        return format!("[{note}]");
    }

    let sign = if line.contains("md-added") {
        "+"
    } else if line.contains("md-removed") {
        "-"
    } else {
        ""
    };

    format!("{sign}{}", visible(line).join(" "))
}

pub(super) fn fenced(lines: &[&str]) -> String {
    format!("```rust\n{}\n```", lines.join("\n"))
}

/// Twenty lines whose eleventh ends in `text`.
pub(super) fn long_code(text: &str) -> String {
    let mut lines: Vec<String> = (0..20).map(|i| format!("line {i}")).collect();
    lines[10] = format!("line 10 {text}");

    format!("```\n{}\n```", lines.join("\n"))
}
