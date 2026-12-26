use std::path::Path;

/// Each reason the log at `path` keeps, oldest first, without the time it was written.
pub(crate) fn reasons(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| line.split_once(' ').unwrap().1.to_owned())
        .collect()
}
