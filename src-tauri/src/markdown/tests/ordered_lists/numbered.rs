use crate::markdown::tests::fixtures::words;

/// Each item that states its number, as the number and the item's words.
pub(super) fn numbered(html: &str) -> Vec<String> {
    html.split("<li")
        .skip(1)
        .filter_map(|item| {
            let (attributes, content) = item.split_once('>')?;
            let (_, value) = attributes.split_once("value=\"")?;
            let (number, _) = value.split_once('"')?;

            Some(format!("{number} {}", words(content)))
        })
        .collect()
}

/// Fifteen items whose eighth ends in `text`.
pub(super) fn items_from(start: usize, text: &str) -> String {
    let mut items: Vec<String> = (0..15)
        .map(|i| format!("{}. item {i}", start + i))
        .collect();
    items[7] = format!("{} {text}", items[7]);

    items.join("\n")
}
