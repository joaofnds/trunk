use crate::commands::markdown::legibility::visible;

/// `count` list items, `- item 0` onwards.
pub(crate) fn items(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("- item {i}")).collect()
}

/// A list of `count` items, the one at `changed_at` ending in `text`.
pub(crate) fn list_doc(count: usize, changed_at: usize, text: &str) -> String {
    let mut items = items(count);
    items[changed_at] = format!("- item {changed_at} {text}");

    items.join("\n")
}

/// A list of twenty checkboxes, the tenth reading `text`.
pub(crate) fn task_list(text: &str) -> String {
    let mut tasks: Vec<String> = (0..20).map(|i| format!("- [ ] step {i}")).collect();
    tasks[9] = format!("- [ ] step {text}");

    tasks.join("\n")
}

/// `markdown` inside a blockquote.
pub(crate) fn quoted(markdown: &str) -> String {
    let lines: Vec<String> = markdown.lines().map(|line| format!("> {line}")).collect();

    lines.join("\n")
}

/// The words `html` puts on screen.
pub(crate) fn words(html: &str) -> String {
    visible(html).join(" ")
}

/// The number shown after each `word` in `html`, which says which of a list's items are on
/// screen.
pub(crate) fn numbers_after(word: &str, html: &str) -> Vec<usize> {
    visible(html)
        .windows(2)
        .filter(|pair| pair[0] == word)
        .filter_map(|pair| pair[1].trim_end_matches(':').parse().ok())
        .collect()
}
