pub(crate) fn sets_naming(name: &str, sets: &[(&'static str, &[&str])]) -> Vec<&'static str> {
    sets.iter()
        .flat_map(|(set, names)| names.iter().filter(|named| **named == name).map(|_| *set))
        .collect()
}
