/// The rule is matched at the start of a line, because the renderer escapes a `#` run in
/// comment or reply text to `\####`.
///
/// Splitting on a word such as "Review:" would read reply text as the boundary.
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
