use crate::markdown::legibility::visible;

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

pub(crate) fn two_line_rules(clause: &str) -> String {
    let rule = |i: usize, clause: &str| {
        format!("- rule {i}: a paragraph about the stage,\n  on a second line{clause}")
    };
    let mut rules: Vec<String> = (0..17).map(|i| rule(i, "")).collect();
    rules[2] = rule(2, clause);

    rules.join("\n")
}

pub(crate) fn long_table(text: &str) -> String {
    let mut rows: Vec<String> = (0..20).map(|i| format!("| row {i} | v |")).collect();
    rows[10] = format!("| row 10 | {text} |");

    format!("| a | b |\n| --- | --- |\n{}", rows.join("\n"))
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
