use crate::commands::markdown::tokens::VOID_TAGS;

#[track_caller]
pub(crate) fn assert_has(html: &str, part: &str) {
    assert!(html.contains(part), "no {part:?} in {html}");
}

#[track_caller]
pub(crate) fn assert_lacks(html: &str, part: &str) {
    assert!(!html.contains(part), "{part:?} in {html}");
}

/// Fails when a tag of `html` closes out of order or never closes. It reads the tags
/// itself, so a word merge is never certified by the check it runs on its own output.
#[track_caller]
pub(crate) fn assert_tag_balanced(html: &str) {
    let mut open: Vec<String> = Vec::new();
    for tag in tags(html) {
        if let Some(closed) = tag.strip_prefix('/') {
            assert_eq!(open.pop().as_deref(), Some(closed), "{html}");
        } else {
            open.push(tag);
        }
    }

    assert!(open.is_empty(), "{open:?} never close in {html}");
}

/// The names of the tags of `html` that open or close an element, a closing one with its
/// slash.
fn tags(html: &str) -> Vec<String> {
    html.split('<')
        .skip(1)
        .filter_map(|rest| rest.split_once('>'))
        .map(|(tag, _)| tag)
        .filter(|tag| !tag.ends_with('/') && !tag.starts_with('!'))
        .map(|tag| {
            tag.chars()
                .take_while(|c| *c == '/' || c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase()
        })
        .filter(|name| !VOID_TAGS.contains(&name.as_str()))
        .collect()
}
