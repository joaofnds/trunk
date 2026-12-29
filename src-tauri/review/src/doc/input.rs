use std::path::PathBuf;

use super::commit_labels::CommitLabels;
use crate::channel::Channel;
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::reviewdb::replies::Reply;
use crate::reviewdb::threads::Thread;
use crate::target::Target;
use crate::thread_state::ThreadState;

pub(crate) struct RenderInput {
    pub review_id: ReviewId,
    pub title: String,
    /// None for an unsent or archived review, which the CLI cannot serve.
    pub cli_binary: Option<PathBuf>,
    pub workdir: Option<PathBuf>,
    pub repo_dir: PathBuf,
    pub commits: CommitLabels,
    pub threads: Vec<DocThread>,
}

pub(crate) struct DocThread {
    pub id: ThreadId,
    pub text: String,
    pub state: ThreadState,
    pub stale: bool,
    pub target: Target,
    pub excerpt: Option<String>,
    pub channel: Channel,
    pub replies: Vec<DocReply>,
}

impl DocThread {
    #[must_use]
    pub(crate) fn new(thread: Thread, replies: Vec<Reply>) -> Self {
        Self {
            id: thread.id,
            text: thread.text,
            state: thread.state,
            stale: thread.stale,
            target: thread.target,
            excerpt: thread.cached_excerpt,
            channel: thread.channel,
            replies: replies
                .into_iter()
                .map(|reply| DocReply {
                    text: reply.text,
                    channel: reply.channel,
                })
                .collect(),
        }
    }
}

pub(crate) struct DocReply {
    pub text: String,
    pub channel: Channel,
}
