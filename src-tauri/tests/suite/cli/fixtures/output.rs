/// The `thread` verb's output is its document section, then a rule on its own
/// line, then the CLI's trailer. Splitting anywhere else, such as on the word
/// "Review:", reads reply text as the boundary, and reply text is
/// whatever a replier typed. The rule is matched at the start of a line: the
/// renderer escapes a `#` run inside comment or reply text to `\####`, so a
/// forged copy never begins its line with a `#`.
pub(crate) fn section_of(output: &str) -> &str {
    let rule_text = " --- end of comment ---";
    let (offset, _run) = output
        .match_indices(rule_text)
        .filter_map(|(at, _)| {
            let before = &output[..at];
            let line_start = before.rfind('\n').map_or(0, |i| i + 1);
            let hashes = &before[line_start..];
            let run = hashes.len();
            let opens_the_line = run > 0 && hashes.chars().all(|c| c == '#');
            let ends_the_line = output[at + rule_text.len()..].starts_with('\n');
            (opens_the_line && ends_the_line).then_some((line_start, run))
        })
        .max_by_key(|(_, run)| *run)
        .expect("the trailer rule separates the section from the trailer");

    &output[..offset]
}

pub(crate) fn parts_missing_from<'part>(text: &str, parts: &[&'part str]) -> Vec<&'part str> {
    parts
        .iter()
        .copied()
        .filter(|part| !text.contains(part))
        .collect()
}
