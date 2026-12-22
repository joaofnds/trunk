use std::fmt::Write;

use super::markdown::{
    emit_fence, fence_language, neutralize_leading_hashes, sanitize_heading_text,
};
use super::{DocReply, DocThread, RenderInput, commit_subject, short_sha};
use crate::types::{Anchor, Channel, ContentPin, Side, Source};

/// Which tree an anchor's line range and excerpt come from — rendered in
/// every anchor heading so `Side::Old` (the parent commit's tree) is never
/// mistaken for current code.
const fn side_label(side: &Side) -> &'static str {
    match side {
        Side::New => "after",
        Side::Old => "before",
    }
}

/// Emits the delimited reviewer-text block — the `**Reviewer:**`/`**Agent
/// reviewer:**` label (picked from the thread's channel, mirroring
/// `emit_replies` below), the comment text, and the trailing blank-line
/// separator. Shared by all four comment-rendering sites so the delimiter
/// convention has one place to change. Comment text runs through
/// `neutralize_leading_hashes` for the reason reply text does: it is spliced
/// into a document handed to an agent as its whole prompt, where a leading
/// `#` run would read as this document's own structure.
fn emit_reviewer_text(out: &mut String, text: &str, channel: Channel) {
    let label = match channel {
        Channel::Human => "Reviewer",
        Channel::Agent => "Agent reviewer",
    };
    let _ = writeln!(out, "**{label}:**");
    let text = neutralize_leading_hashes(text);
    out.push_str(&text);
    if !text.ends_with('\n') {
        out.push('\n');
    }
    let _ = writeln!(out);
}

/// Emit a thread's flat reply list, each carrying its channel attribution —
/// the only distinction between a human reply and an agent's, in the doc as
/// in the UI.
fn emit_replies(out: &mut String, replies: &[DocReply]) {
    for reply in replies {
        let label = match reply.channel {
            Channel::Human => "Human reply",
            Channel::Agent => "Agent reply",
        };
        let _ = writeln!(out, "**{label}:**");
        let text = neutralize_leading_hashes(&reply.text);
        out.push_str(&text);
        if !text.ends_with('\n') {
            out.push('\n');
        }
        let _ = writeln!(out);
    }
}

/// Keeps the `render` partitioning code declarative — match on the variant,
/// not on nested Options. No repository lookup decides which variant a
/// thread gets, nor which section it renders in: an anchored
/// thread's excerpt is whatever the store has, and a commit-level thread
/// renders in its section whether or not the commit still exists.
pub(super) enum ThreadTarget<'c> {
    /// anchor present — grouped and rendered from the stored row alone.
    Anchored {
        thread: &'c DocThread,
        anchor: &'c Anchor,
        info: &'static str,
    },
    /// anchor=None, `commit_oid` present.
    CommitLevel {
        thread: &'c DocThread,
        commit_oid: String,
    },
    /// anchor=None, a content pin present: a comment on a tracked file's own
    /// content, which names a file and a line range but no commit.
    CurrentFile {
        thread: &'c DocThread,
        pin: &'c ContentPin,
        info: &'static str,
    },
    /// anchor=None, `commit_oid=None`: the thread names no target at all.
    NoTarget { thread: &'c DocThread },
}

/// Which shape a thread's stored row gives it. The partition `render` builds
/// per document and the CLI builds for a single thread both come through here,
/// so one thread cannot render in one section from the doc and another from
/// the `thread` verb.
pub(super) fn classify(thread: &DocThread) -> ThreadTarget<'_> {
    if let Some(pin) = &thread.content_pin {
        return ThreadTarget::CurrentFile {
            thread,
            pin,
            info: fence_language(&pin.file_path),
        };
    }

    match (&thread.anchor, &thread.commit_oid) {
        (Some(anchor), _) => {
            let info: &'static str = match anchor.source {
                Source::Diff => "diff",
                Source::FullFile => fence_language(&anchor.file_path),
            };
            ThreadTarget::Anchored {
                thread,
                anchor,
                info,
            }
        }
        (None, Some(commit_oid)) => ThreadTarget::CommitLevel {
            thread,
            commit_oid: commit_oid.clone(),
        },
        (None, None) => ThreadTarget::NoTarget { thread },
    }
}

/// One thread's section of the review document.
///
/// The section is its heading, the excerpt or commit label its shape calls for,
/// the comment text, and the replies. The CLI's `thread` verb serves this same
/// string, so an agent reading one thread and an agent reading the whole
/// document see one format.
#[must_use]
pub fn render_thread_section(session: &RenderInput, thread: &DocThread) -> String {
    let mut out = String::new();
    emit_thread_section(&mut out, session, &classify(thread));

    out
}

/// Excerpt FIRST, comment text after, straight from the stored row and
/// never re-resolved from the repository. A thread whose excerpt is missing
/// says so rather than rendering an empty fence a reader would take for empty
/// code.
fn emit_excerpt(out: &mut String, thread: &DocThread, info: &str) {
    if thread.whole_file {
        return;
    }

    if let Some(excerpt) = &thread.excerpt {
        emit_fence(out, excerpt, info);
    } else {
        out.push_str("No excerpt was captured for this thread.\n\n");
    }
}

/// The suffix a thread's heading carries when the code it was written against
/// is gone. Empty for a fresh thread, so no reader has to learn a second
/// heading shape for the ordinary case.
#[must_use]
pub const fn stale_marker(stale: bool) -> &'static str {
    if stale { " (stale)" } else { "" }
}

/// How a heading names what its thread is about: a `:Lstart-Lend` range after
/// the file, or `whole file, ` inside the parenthesis. A thread about the whole
/// file prints no range, since its lines are only where the file spanned.
fn heading_scope(thread: &DocThread, start: u32, end: u32) -> (String, &'static str) {
    if thread.whole_file {
        (String::new(), "whole file, ")
    } else {
        (format!(":L{start}-L{end}"), "")
    }
}

/// The per-thread body all three document sections and the CLI's `thread`
/// verb emit. Heading depth is the section's, not a parameter: an anchored
/// thread sits under its `### file (sha)` group heading, the other two shapes
/// under their `##` section.
pub(super) fn emit_thread_section(out: &mut String, session: &RenderInput, target: &ThreadTarget) {
    let thread = match target {
        ThreadTarget::Anchored {
            anchor,
            info,
            thread,
        } => {
            emit_anchored_heading(out, thread, anchor);
            emit_excerpt(out, thread, info);
            thread
        }
        ThreadTarget::CommitLevel { thread, commit_oid } => {
            let short = short_sha(commit_oid);
            let subject = sanitize_heading_text(&commit_subject(session, commit_oid));
            emit_heading(out, "###", thread, &format!("{short} -- {subject}"));
            thread
        }
        ThreadTarget::CurrentFile { thread, pin, info } => {
            // No sha: the pin names the file's content as it stands, not a
            // commit's tree, so there is nothing to shorten into the heading.
            let file_path = sanitize_heading_text(&pin.file_path);
            let (range, scope) = heading_scope(thread, pin.start_line, pin.end_line);
            let subject = format!("{file_path}{range} ({scope}current file)");
            emit_heading(out, "####", thread, &subject);
            emit_excerpt(out, thread, info);
            thread
        }
        ThreadTarget::NoTarget { thread } => {
            emit_heading(out, "###", thread, "Comment with no anchor");
            thread
        }
    };

    emit_reviewer_text(out, &thread.text, thread.channel);
    emit_replies(out, &thread.replies);
}

fn emit_heading(out: &mut String, level: &str, thread: &DocThread, subject: &str) {
    let _ = writeln!(
        out,
        "{level} [{id}] {subject}: {state}{stale}\n",
        id = thread.id,
        state = thread.state.as_str(),
        stale = stale_marker(thread.stale),
    );
}

fn emit_anchored_heading(out: &mut String, thread: &DocThread, anchor: &Anchor) {
    let file_path = sanitize_heading_text(&anchor.file_path);
    let (range, scope) = heading_scope(thread, anchor.start_line, anchor.end_line);
    let short = short_sha(&anchor.commit_oid);
    let side = side_label(&anchor.side);
    emit_heading(
        out,
        "####",
        thread,
        &format!("{file_path}{range} ({scope}{short}, {side})"),
    );
    if anchor.side == Side::Old {
        let _ = writeln!(
            out,
            "This is the code as it stood before {short}; if it is gone from the current file, the comment is about its removal or replacement, so answer it and do not restore the old text.\n"
        );
    }
}
