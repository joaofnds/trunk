/// `text` marked as a word that left.
pub(crate) fn removed(text: &str) -> String {
    format!(r#"<del class="md-word-delete">{text}</del>"#)
}

/// `text` marked as a word that arrived.
pub(crate) fn added(text: &str) -> String {
    format!(r#"<ins class="md-word-add">{text}</ins>"#)
}

/// What each word mark of `html` wraps, in reading order.
pub(crate) fn marked_text(html: &str) -> Vec<String> {
    html.split(r#" class="md-word-"#)
        .skip(1)
        .filter_map(|rest| {
            let (class, marked) = rest.split_once("\">")?;
            let close = if class == "delete" {
                "</del>"
            } else {
                "</ins>"
            };
            let (text, _) = marked.split_once(close)?;

            Some(text.to_string())
        })
        .collect()
}
