//! What the renderer is given: a review's stored rows and where its repository is.

use super::commit_labels::CommitLabels;
use crate::reviewdb::replies::Reply;
use crate::reviewdb::threads::Thread;
use crate::types::{Anchor, Channel, ContentPin, ThreadState};
use std::path::PathBuf;

/// What the renderer needs from one review.
///
/// Store-shaped: the command layer and the CLI both fill it from `reviews`, `threads`
/// and `replies` rows plus the repo paths they already hold, and neither opens the
/// repository for it.
pub struct RenderInput {
    pub review_id: String,
    pub title: String,
    /// The binary answering the review verbs: [`answering_binary`] at
    /// generation time, `Some` only for a review visible to the agent.
    /// The CLI cannot serve an unsent or archived one, so its doc omits the instructions.
    /// The path is the caller's fact, like the two below:
    /// the renderer stays pure.
    pub cli_binary: Option<PathBuf>,
    /// The worktree root, `None` for a bare repository, which changes the
    /// header's editing instructions.
    pub workdir: Option<PathBuf>,
    /// The repository directory itself (a bare repo's own path); names the
    /// repo when there is no worktree.
    pub repo_dir: PathBuf,
    pub commits: CommitLabels,
    pub threads: Vec<DocThread>,
}

/// One thread as the renderer wants it.
///
/// Every excerpt comes from `excerpt`; no repository lookup decides which section a
/// thread renders in.
pub struct DocThread {
    pub id: String,
    pub text: String,
    pub state: ThreadState,
    pub stale: bool,
    pub anchor: Option<Anchor>,
    pub commit_oid: Option<String>,
    pub content_pin: Option<ContentPin>,
    /// About the whole file: the heading names the file with no lines, and
    /// no excerpt is printed.
    pub whole_file: bool,
    pub excerpt: Option<String>,
    pub channel: Channel,
    pub replies: Vec<DocReply>,
}

impl DocThread {
    #[must_use]
    pub fn new(thread: Thread, replies: Vec<Reply>) -> Self {
        Self {
            id: thread.id,
            text: thread.text,
            state: thread.state,
            stale: thread.stale,
            anchor: thread.anchor,
            commit_oid: thread.commit_oid,
            content_pin: thread.content_pin,
            whole_file: thread.whole_file,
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

/// A thread's reply as the renderer wants it. It has no anchor and no state, since
/// both belong to the thread.
pub struct DocReply {
    pub text: String,
    pub channel: Channel,
}
