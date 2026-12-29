use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use crate::anchor::{Anchor, FileLines, Side, Source};
use crate::reviewdb::anchor::from_row;
use crate::reviewdb::statements::Statements;
use crate::target::Target;
use crate::test_review::run_of;

pub(super) fn an_anchor() -> Anchor {
    Anchor {
        commit_oid: CommitId::repeating('a'),
        lines: FileLines {
            file_path: "src/a.rs".to_string(),
            source: Source::FullFile,
            side: Side::Old,
            span: run_of(3..=9).into(),
        },
    }
}

pub(super) fn read_row(select: &str) -> Result<Target, TrunkError> {
    let connection = rusqlite::Connection::open_in_memory().unwrap();

    connection.one(select, [], from_row)
}

pub(super) fn read_lines_from(start_line: i64) -> Result<Target, TrunkError> {
    read_row(&format!(
        "SELECT 'diff' AS anchor_kind, '{}' AS commit_oid, 'src/a.rs' AS file_path,
                'FullFile' AS source, 'Old' AS side, {start_line} AS start_line, 9 AS end_line,
                0 AS whole_file",
        CommitId::repeating('a')
    ))
}
