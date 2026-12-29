use trunk_git::commit_id::CommitId;

use crate::anchor::{Anchor, FileLines, Source};
use crate::reviewdb::drafts::Draft;
use crate::target::{Scope, Target};
use crate::test_review::{Comment, lines_of};

pub(crate) fn draft(text: &str) -> Draft {
    Draft {
        text: text.to_string(),
        commit_oid: None,
        lines: lines_of("src/lib/foo.rs", 12..=34),
        whole_file: false,
    }
}

pub(crate) fn full_file_comment(
    excerpt: &str,
    start_line: u32,
    end_line: u32,
    scope: Scope,
) -> Comment {
    let anchor = Anchor {
        commit_oid: CommitId::repeating('a'),
        lines: FileLines {
            source: Source::FullFile,
            ..lines_of("src/lib/foo.rs", start_line..=end_line)
        },
    };

    Comment::saying("full file")
        .on(Target::Diff { anchor, scope })
        .quoting(excerpt)
}
