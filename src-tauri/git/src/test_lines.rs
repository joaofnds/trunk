#[must_use]
pub fn numbered(rewritten: &[u32]) -> String {
    (1..=30)
        .map(|number| {
            if rewritten.contains(&number) {
                format!("line {number} rewritten\n")
            } else {
                format!("line {number}\n")
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) fn lines(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}
