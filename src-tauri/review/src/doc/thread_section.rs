use std::fmt::Write;

use super::markdown::{
    emit_fence, fence_language, neutralize_leading_hashes, sanitize_heading_text,
};
use super::{CommitLabels, DocReply, DocThread, short_sha};
use crate::anchor::{Anchor, Side, Source};
use crate::channel::Channel;
use crate::content_pin::ContentPin;
use crate::target::{Scope, Target};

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

/// One thread's section of the review document.
///
/// The section is its heading, the excerpt or commit label its shape calls for,
/// the comment text, and the replies. The CLI's `thread` verb serves this same
/// string, so an agent reading one thread and an agent reading the whole
/// document see one format.
pub(super) fn render_thread_section(commits: &CommitLabels, thread: &DocThread) -> String {
    let mut out = String::new();
    emit_thread_section(&mut out, commits, thread);

    out
}

/// Excerpt FIRST, comment text after, straight from the stored row and
/// never re-resolved from the repository. A thread whose excerpt is missing
/// says so rather than rendering an empty fence a reader would take for empty
/// code.
fn emit_excerpt(out: &mut String, thread: &DocThread, scope: Scope, info: &str) {
    if scope == Scope::WholeFile {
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
fn heading_scope(scope: Scope, start: u32, end: u32) -> (String, &'static str) {
    match scope {
        Scope::WholeFile => (String::new(), "whole file, "),
        Scope::Lines => (format!(":L{start}-L{end}"), ""),
    }
}

/// The per-thread body every document section and the CLI's `thread` verb emit.
///
/// What a thread is about comes from its stored row alone, so a note on a commit reads
/// the same whether or not the commit still exists. Heading depth is the section's: a
/// thread on a commit's code sits under its `### file (sha)` group heading, the others
/// under their `##` section.
pub(super) fn emit_thread_section(out: &mut String, commits: &CommitLabels, thread: &DocThread) {
    match &thread.target {
        Target::Diff { anchor, scope } => {
            emit_diff_heading(out, thread, anchor, *scope);
            emit_excerpt(out, thread, *scope, excerpt_language(anchor));
        }
        Target::Commit(oid) => {
            let short = short_sha(oid);
            let subject = sanitize_heading_text(commits.subject(oid));
            emit_heading(out, "###", thread, &format!("{short} -- {subject}"));
        }
        Target::CurrentFile { pin, scope } => {
            emit_current_file_heading(out, thread, pin, *scope);
            emit_excerpt(out, thread, *scope, fence_language(&pin.file_path));
        }
        Target::None => emit_heading(out, "###", thread, "Comment with no anchor"),
    }

    emit_reviewer_text(out, &thread.text, thread.channel);
    emit_replies(out, &thread.replies);
}

fn excerpt_language(anchor: &Anchor) -> &'static str {
    match anchor.source {
        Source::Diff => "diff",
        Source::FullFile => fence_language(&anchor.file_path),
    }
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

fn emit_diff_heading(out: &mut String, thread: &DocThread, anchor: &Anchor, scope: Scope) {
    let file_path = sanitize_heading_text(&anchor.file_path);
    let (range, scope) = heading_scope(scope, anchor.start_line, anchor.end_line);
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

/// No sha: the pin names the file's content as it stands, not a commit's tree, so there
/// is nothing to shorten into the heading.
fn emit_current_file_heading(out: &mut String, thread: &DocThread, pin: &ContentPin, scope: Scope) {
    let file_path = sanitize_heading_text(&pin.file_path);
    let (range, scope) = heading_scope(scope, pin.start_line, pin.end_line);
    emit_heading(
        out,
        "####",
        thread,
        &format!("{file_path}{range} ({scope}current file)"),
    );
}
