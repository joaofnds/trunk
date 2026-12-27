use std::path::Path;

/// Oldest first, without the time each was written.
pub(crate) fn reasons(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| line.split_once(' ').unwrap().1.to_owned())
        .collect()
}
