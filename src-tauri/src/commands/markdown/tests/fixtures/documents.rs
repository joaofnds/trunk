use crate::commands::markdown::legibility::visible;

pub(crate) fn items(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("- item {i}")).collect()
}

pub(crate) fn list_doc(count: usize, changed_at: usize, text: &str) -> String {
    let mut items = items(count);
    items[changed_at] = format!("- item {changed_at} {text}");

    items.join("\n")
}

pub(crate) fn task_list(text: &str) -> String {
    let mut tasks: Vec<String> = (0..20).map(|i| format!("- [ ] step {i}")).collect();
    tasks[9] = format!("- [ ] step {text}");

    tasks.join("\n")
}

pub(crate) fn quoted(markdown: &str) -> String {
    let lines: Vec<String> = markdown.lines().map(|line| format!("> {line}")).collect();

    lines.join("\n")
}

pub(crate) fn words(html: &str) -> String {
    visible(html).join(" ")
}

pub(crate) fn numbers_after(word: &str, html: &str) -> Vec<usize> {
    visible(html)
        .windows(2)
        .filter(|pair| pair[0] == word)
        .filter_map(|pair| pair[1].trim_end_matches(':').parse().ok())
        .collect()
}
