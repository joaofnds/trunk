use crate::anchor::{Anchor, FileLines, Side, Source};
use crate::channel::Channel;
use crate::content_pin::ContentPin;
use crate::doc::{CommitLabels, DocThread, RenderInput};
use crate::reviewdb::commits::ReviewCommit;
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::reviewdb::snapshots::RepoSnapshots;
use crate::target::{Scope, Target};
use crate::thread_state::ThreadState;
use std::path::PathBuf;

pub(crate) const BASE: &str = "1111111111111111111111111111111111111111";
pub(crate) const EDIT: &str = "2222222222222222222222222222222222222222";

/// An unsent review of `BASE` and `EDIT` in the working tree at `/work/pager`.
pub(crate) fn review(threads: Vec<DocThread>) -> RenderInput {
    RenderInput {
        review_id: ReviewId::from("3F7K2QAB"),
        title: "Paging from the end".to_string(),
        cli_binary: None,
        workdir: Some(PathBuf::from("/work/pager")),
        repo_dir: PathBuf::from("/work/pager/.git"),
        commits: labels(),
        threads,
    }
}

/// The same review in the bare repository at `/srv/pager.git`.
pub(crate) fn bare_review(threads: Vec<DocThread>) -> RenderInput {
    RenderInput {
        workdir: None,
        repo_dir: PathBuf::from("/srv/pager.git"),
        ..review(threads)
    }
}

pub(crate) fn labels() -> CommitLabels {
    let commit = |oid: &str, subject: &str| ReviewCommit {
        oid: oid.to_string(),
        subject: subject.to_string(),
    };

    CommitLabels {
        commits: vec![
            commit(BASE, "Add the pager"),
            commit(EDIT, "Page from the end"),
        ],
        snapshots: RepoSnapshots::default(),
    }
}

/// An open comment of the reviewer's about nothing in particular.
pub(crate) fn on_nothing(id: &str) -> DocThread {
    DocThread {
        id: ThreadId::from(id),
        text: "Please look again.".to_string(),
        state: ThreadState::Open,
        stale: false,
        target: Target::None,
        excerpt: None,
        channel: Channel::Human,
        replies: vec![],
    }
}

pub(crate) fn on_commit(id: &str) -> DocThread {
    DocThread {
        target: Target::Commit(EDIT.to_string()),
        ..on_nothing(id)
    }
}

pub(crate) fn on_code(id: &str) -> DocThread {
    DocThread {
        target: Target::Diff {
            anchor: code_at(),
            scope: Scope::Lines,
        },
        excerpt: Some("let last = rows.len();\nlast - page\n".to_string()),
        ..on_nothing(id)
    }
}

pub(crate) fn on_current_file(id: &str) -> DocThread {
    DocThread {
        target: Target::CurrentFile {
            pin: ContentPin {
                file_path: "src/pager.rs".to_string(),
                block: "let last = rows.len();\nlast - page".to_string(),
                ordinal: 0,
                start_line: 3,
                end_line: 4,
            },
            scope: Scope::Lines,
        },
        excerpt: Some("let last = rows.len();\nlast - page".to_string()),
        ..on_nothing(id)
    }
}

/// Two lines of a file as `EDIT` left it.
pub(crate) fn code_at() -> Anchor {
    Anchor {
        commit_oid: EDIT.to_string(),
        lines: FileLines {
            file_path: "src/pager.rs".to_string(),
            source: Source::FullFile,
            side: Side::New,
            start_line: 3,
            end_line: 4,
        },
    }
}
