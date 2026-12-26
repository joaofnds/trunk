use crate::anchor::{Anchor, FileLines, Source};
use crate::channel::Channel;
use crate::delivery::Delivery;
use crate::reviewdb;
use crate::reviewdb::drafts::Draft;
use crate::reviewdb::ids::{ReplyId, ThreadId};
use crate::reviewdb::threads::NewThread;
use crate::target::{Scope, Target};
use crate::test_review::{Comment, lines_of};
use trunk_git::commit_id::CommitId;

pub(crate) fn draft(text: &str) -> Draft {
    Draft {
        text: text.to_string(),
        commit_oid: None,
        lines: lines_of("src/lib/foo.rs", 12..=34),
        whole_file: false,
    }
}

pub(crate) fn submission(text: &str) -> NewThread {
    on_some_lines(text).into()
}

pub(crate) fn held(text: &str) -> NewThread {
    on_some_lines(text).held().into()
}

fn on_some_lines(text: &str) -> Comment {
    Comment::saying(text)
        .on_lines("src/lib/foo.rs", 12..=34)
        .quoting("let x = 1;")
}

pub(crate) fn full_file_submission(
    excerpt: &str,
    start_line: u32,
    end_line: u32,
    scope: Scope,
) -> NewThread {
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
        .into()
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

pub(crate) fn member(oid: CommitId, subject: &str) -> reviewdb::commits::ReviewCommit {
    reviewdb::commits::ReviewCommit {
        oid,
        subject: subject.to_string(),
    }
}
