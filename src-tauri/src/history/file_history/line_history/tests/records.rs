use trunk_git::error::TrunkError;

use crate::history::file_history::line_history::{LineChange, LineLog};

pub(super) fn record(commit: &str, patch: &str) -> String {
    format!(
        "\x1e{commit}\0\0Leo\0leo@example.invalid\x00200\0Ci\0ci@example.invalid\x00300\0Wait\0\n{patch}"
    )
}

pub(super) fn changes_in(records: &str) -> Result<Vec<LineChange>, TrunkError> {
    let log = LineLog {
        path: &"retry.ts".into(),
        records: records.as_bytes(),
    };

    log.changes()
}
