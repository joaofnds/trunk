pub(super) fn missing_from<'a>(registered: &[&str], named: &[&'a str]) -> Vec<&'a str> {
    named
        .iter()
        .copied()
        .filter(|name| !registered.contains(name))
        .collect()
}
