use trunk_git::commit_id::CommitId;

use super::fixtures::{code_at, on_code};
use crate::anchor::{Anchor, FileLines};
use crate::doc::DocThread;
use crate::target::{Scope, Target};
use crate::test_review::run_of;

pub(super) fn on_line(id: &str, file: &str, commit_oid: CommitId, line: u32) -> DocThread {
    DocThread {
        target: Target::Diff {
            anchor: Anchor {
                commit_oid,
                lines: FileLines {
                    file_path: file.to_string(),
                    span: run_of(line..=line).into(),
                    ..code_at().lines
                },
            },
            scope: Scope::Lines,
        },
        ..on_code(id)
    }
}
