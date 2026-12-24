/// Marks each member of a written TypeScript type `readonly`, and each list as one nobody
/// changes.
pub(super) fn read_only(written: &str) -> String {
    let mut marked = String::new();
    let mut rest = written;
    while let Some(opening) = rest.find(['{', ',']) {
        let (before, member) = rest.split_at(opening + 1 + leading(&rest[opening + 1..]));
        marked.push_str(before);
        if names_a_member(member) {
            marked.push_str("readonly ");
        }
        rest = member;
    }

    (marked + rest).replace("Array<", "ReadonlyArray<")
}

/// How much of `text` is the space and the doc comment in front of a member.
fn leading(text: &str) -> usize {
    let start = text.trim_start();
    let documented = start
        .strip_prefix("/**")
        .and_then(|comment| comment.split_once("*/"))
        .map_or(start, |(_, after)| after.trim_start());

    text.len() - documented.len()
}

fn names_a_member(text: &str) -> bool {
    let after_name = text
        .trim_start_matches(|letter: char| letter.is_alphanumeric() || matches!(letter, '_' | '"'));
    let named = after_name.len() < text.len();

    text.starts_with("[key in ")
        || named && (after_name.starts_with(": ") || after_name.starts_with("?: "))
}

mod tests;
