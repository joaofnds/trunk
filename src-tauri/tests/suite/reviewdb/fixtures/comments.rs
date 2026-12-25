use trunk_git::commit_id::CommitId;
use trunk_review::anchor::{Anchor, FileLines, Side, Source};
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::drafts::Draft;
use trunk_review::reviewdb::ids::{ReplyId, ThreadId};
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::target::{Scope, Target};

/// An unsent comment on an uncommitted change.
pub(crate) fn draft(text: &str) -> Draft {
    Draft {
        text: text.to_string(),
        commit_oid: None,
        lines: diff_anchor().lines,
        whole_file: false,
    }
}

/// A comment on `anchor`'s lines rather than its whole file.
pub(crate) const fn on_lines(anchor: Anchor) -> Target {
    Target::Diff {
        anchor,
        scope: Scope::Lines,
    }
}

pub(crate) fn diff_anchor() -> Anchor {
    Anchor {
        commit_oid: CommitId::repeating('a'),
        lines: FileLines {
            file_path: "src/lib/foo.rs".to_string(),
            source: Source::Diff,
            side: Side::New,
            start_line: 12,
            end_line: 34,
        },
    }
}

pub(crate) fn submission(text: &str) -> NewThread {
    NewThread {
        text: text.to_string(),
        target: Target::Diff {
            anchor: diff_anchor(),
            scope: Scope::Lines,
        },
        cached_excerpt: Some("let x = 1;".to_string()),
        delivery: Delivery::Send,
    }
}

pub(crate) fn held(text: &str) -> NewThread {
    NewThread {
        delivery: Delivery::Hold,
        ..submission(text)
    }
}

pub(crate) fn full_file_submission(
    excerpt: &str,
    start_line: u32,
    end_line: u32,
    scope: Scope,
) -> NewThread {
    NewThread {
        target: Target::Diff {
            anchor: Anchor {
                lines: FileLines {
                    source: Source::FullFile,
                    start_line,
                    end_line,
                    ..diff_anchor().lines
                },
                ..diff_anchor()
            },
            scope,
        },
        cached_excerpt: Some(excerpt.to_string()),
        ..submission("full file")
    }
}

pub(crate) fn reply_from(
    store: &reviewdb::Store,
    repo: &std::path::Path,
    thread_id: &ThreadId,
    channel: Channel,
) -> ReplyId {
    store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                repo,
                thread_id,
                "a reply",
                channel,
                Delivery::Send,
                1_001,
            )
        })
        .unwrap()
}

/// Store the reviewer's reply `text`, at the same time whatever the text.
pub(crate) fn human_reply(
    store: &reviewdb::Store,
    repo: &std::path::Path,
    thread_id: &ThreadId,
    text: &str,
) -> ReplyId {
    let (channel, delivery) = (Channel::Human, Delivery::Send);
    store
        .write(|tx| reviewdb::replies::add(tx, repo, thread_id, text, channel, delivery, 1_001))
        .unwrap()
}

/// A commit-set member with the subject a test stores it under.
pub(crate) fn member(oid: CommitId, subject: &str) -> reviewdb::commits::ReviewCommit {
    reviewdb::commits::ReviewCommit {
        oid,
        subject: subject.to_string(),
    }
}
