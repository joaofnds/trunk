use crate::anchor::{Anchor, FileLines, Side, Source};
use crate::delivery::Delivery;
use crate::reviewdb::threads::NewThread;
use crate::target::{Scope, Target};
use trunk_git::commit_id::CommitId;

/// A sent comment on the fourth line of `a.txt` as `commit_oid` has it.
pub(super) fn on_line_four(commit_oid: CommitId) -> NewThread {
    NewThread {
        text: "why four?".into(),
        target: Target::Diff {
            anchor: Anchor {
                commit_oid,
                lines: FileLines {
                    file_path: "a.txt".into(),
                    source: Source::Diff,
                    side: Side::New,
                    start_line: 4,
                    end_line: 4,
                },
            },
            scope: Scope::Lines,
        },
        cached_excerpt: None,
        delivery: Delivery::Send,
    }
}
