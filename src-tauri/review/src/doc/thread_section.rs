use std::fmt::Write;

use super::markdown::{
    Fence, emit_fence, fence_language, neutralize_leading_hashes, sanitize_heading_text,
};
use super::{CommitLabels, DocThread, short_sha};
use crate::anchor::{Anchor, Side, Source};
use crate::channel::Channel;
use crate::content_pin::ContentPin;
use crate::target::{Scope, Target};

/// Which tree the lines and the excerpt of an anchor come from.
const fn side_label(side: &Side) -> &'static str {
    match side {
        Side::New => "after",
        Side::Old => "before",
    }
}

/// A comment or a reply.
struct Written<'a> {
    author: &'a str,
    text: &'a str,
}

fn emit_text(out: &mut String, Written { author, text }: Written<'_>) {
    let text = neutralize_leading_hashes(text);

    let _ = writeln!(out, "**{author}:**");
    out.push_str(&text);
    if !text.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
}

/// One thread's section of the document, which the CLI's `thread` verb prints too, so an agent
/// reads one format in both.
pub(super) fn render_thread_section(commits: &CommitLabels, thread: &DocThread) -> String {
    let mut out = String::new();
    emit_thread_section(&mut out, commits, thread);

    out
}

/// The code the comment was written against, as it was stored. A missing one is said to be,
/// since an empty fence would read as empty code.
fn emit_excerpt(out: &mut String, thread: &DocThread, scope: Scope, info: &str) {
    if scope == Scope::WholeFile {
        return;
    }

    if let Some(excerpt) = &thread.excerpt {
        emit_fence(
            out,
            Fence {
                info,
                body: excerpt,
            },
        );
    } else {
        out.push_str("No excerpt was captured for this thread.\n\n");
    }
}

/// What the heading of a thread ends with when the code it was written against is gone.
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

/// What a thread is about comes from its stored row alone, so a note on a commit reads the
/// same whether or not the commit still exists. A thread on a commit's code sits under the
/// `###` heading of its file, and the others under the `##` heading of their section.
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

    let reviewer = match thread.channel {
        Channel::Human => "Reviewer",
        Channel::Agent => "Agent reviewer",
    };
    emit_text(
        out,
        Written {
            author: reviewer,
            text: &thread.text,
        },
    );
    for reply in &thread.replies {
        let author = match reply.channel {
            Channel::Human => "Human reply",
            Channel::Agent => "Agent reply",
        };
        emit_text(
            out,
            Written {
                author,
                text: &reply.text,
            },
        );
    }
}

fn excerpt_language(anchor: &Anchor) -> &'static str {
    match anchor.lines.source {
        Source::Diff => "diff",
        Source::FullFile => fence_language(&anchor.lines.file_path),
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
    let file_path = sanitize_heading_text(&anchor.lines.file_path);
    let (range, scope) = heading_scope(scope, anchor.lines.start_line, anchor.lines.end_line);
    let short = short_sha(&anchor.commit_oid);
    let side = side_label(&anchor.lines.side);
    emit_heading(
        out,
        "####",
        thread,
        &format!("{file_path}{range} ({scope}{short}, {side})"),
    );
    if anchor.lines.side == Side::Old {
        let _ = writeln!(
            out,
            "This is the code as it stood before {short}; if it is gone from the current file, the comment is about its removal or replacement, so answer it and do not restore the old text.\n"
        );
    }
}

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

#[cfg(test)]
mod tests;
