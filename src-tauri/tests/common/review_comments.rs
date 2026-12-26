use trunk_git::commit_id::CommitId;
use trunk_review::anchor::{Anchor, FileLines, Side, Source};
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::target::{Scope, Target};

pub(crate) fn comment_on(commit_oid: CommitId) -> NewThread {
    NewThread {
        text: "about the commit".to_owned(),
        target: Target::Diff {
            anchor: Anchor {
                commit_oid,
                lines: FileLines {
                    file_path: "a.txt".to_owned(),
                    source: Source::Diff,
                    side: Side::New,
                    start_line: 1,
                    end_line: 1,
                },
            },
            scope: Scope::Lines,
        },
        cached_excerpt: None,
        delivery: Delivery::Send,
    }
}
