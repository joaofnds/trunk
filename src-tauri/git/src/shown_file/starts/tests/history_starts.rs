use crate::line_origin::Version;
use crate::shown_file::starts::file_history_starts;

pub(super) fn starts_of(version: &Version) -> Vec<String> {
    file_history_starts(version)
        .unwrap()
        .into_iter()
        .map(|start| start.commit.to_string())
        .collect()
}
