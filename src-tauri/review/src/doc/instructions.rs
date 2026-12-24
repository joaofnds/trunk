use std::path::Path;

use super::RenderInput;
use super::markdown::{Fence, emit_fence, inline_code, sanitize_heading_text};
use super::rules::{
    COMMIT_OVERRIDE, EDIT_THE_WORKING_TREE, FIND_THE_CODE, FRESHNESS_RULE, GIT_READ_RULE,
    GIT_WRITE_BAN, LEAVE_SETTLED_COMMENTS, NOTHING_TO_CHECK, PREFER_THE_CLI, PROVENANCE_RULE,
    REPORT_FORMAT, RUN_THE_CHECK, UNCOMMITTED_DIFF, VERBATIM_TEXT, WATCH_STALE_DELAY,
    WHAT_THE_COMMANDS_DO,
};

/// The instruction half of the document: what the agent is asked to do, where, and what it
/// must not touch. Nothing wraps the document on its way to the agent, so this is all it is
/// told.
pub(super) fn emit_header(out: &mut String, session: &RenderInput) {
    let settled = session
        .threads
        .iter()
        .filter(|thread| thread.state.is_settled())
        .count();
    let count = session.threads.len() - settled;

    emit_title(out, session);
    emit_task(out, count);
    if settled > 0 {
        emit_paragraph(out, LEAVE_SETTLED_COMMENTS);
    }
    match &session.workdir {
        Some(root) => emit_working_tree(out, root),
        None => emit_bare_repository(out, &session.repo_dir),
    }
    emit_paragraph(out, FIND_THE_CODE);
    emit_paragraph(out, FRESHNESS_RULE);
    if session.workdir.is_some() {
        emit_paragraph(
            out,
            &format!("{GIT_WRITE_BAN} {COMMIT_OVERRIDE} {UNCOMMITTED_DIFF} {GIT_READ_RULE}"),
        );
        emit_paragraph(out, RUN_THE_CHECK);
    } else {
        emit_paragraph(
            out,
            &format!("{GIT_WRITE_BAN} {COMMIT_OVERRIDE} {GIT_READ_RULE}"),
        );
        emit_paragraph(out, NOTHING_TO_CHECK);
    }
    emit_paragraph(out, VERBATIM_TEXT);
    emit_paragraph(out, PROVENANCE_RULE);
    if let Some(binary) = &session.cli_binary {
        emit_review_commands(out, binary);
    }
    emit_report_format(out, count);
}

fn emit_title(out: &mut String, session: &RenderInput) {
    let name = sanitize_heading_text(&repo_name(session));
    let title = sanitize_heading_text(&session.title);

    emit_paragraph(out, &format!("# Code review: {name}"));
    emit_paragraph(out, &format!("Review `{}`: {title}", session.review_id));
}

/// The name of the folder the repository is in, or of a bare repository's own.
fn repo_name(session: &RenderInput) -> String {
    session
        .workdir
        .as_deref()
        .unwrap_or(&session.repo_dir)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("repository")
        .to_string()
}

fn emit_task(out: &mut String, count: usize) {
    let comments = if count == 1 { "comment" } else { "comments" };

    emit_paragraph(
        out,
        &format!(
            "This review contains {count} {comments}. For each one, either make the change it asks for, answer it if it asks a question or you disagree with it, say what stopped you if you could not act on it, or say so if it doesn't ask for anything. Read anything you need, but change only what a comment asks for; list any other file you had to touch in the `touched:` line below."
        ),
    );
}

fn emit_working_tree(out: &mut String, root: &Path) {
    emit_paragraph(out, EDIT_THE_WORKING_TREE);
    emit_paragraph(
        out,
        &format!(
            "File paths in the headings below are relative to {}. If that directory does not exist here, stop and say so rather than guessing at a path.",
            quoted_path(root)
        ),
    );
}

fn emit_bare_repository(out: &mut String, git_dir: &Path) {
    emit_paragraph(
        out,
        &format!(
            "This repository has no working tree, so there are no files to edit: answer the comments instead of changing code, and read code with `git --no-optional-locks show <commit>:<path>` from {} rather than from disk.",
            quoted_path(git_dir)
        ),
    );
    emit_paragraph(
        out,
        "Paths in the headings below are repository-relative, so use them verbatim in the command above.",
    );
}

fn quoted_path(path: &Path) -> String {
    inline_code(&sanitize_heading_text(&path.display().to_string()))
}

/// The commands that answer the review through `binary`.
fn emit_review_commands(out: &mut String, binary: &Path) {
    let trunk = shell_word(binary);
    let commands = [
        "list",
        "show <review-id>",
        "threads <review-id> [--state <state>]",
        "thread <thread-id> [--json]",
        "reply <thread-id> <text> | --stdin",
        "address <thread-id>",
        "watch [--json]",
    ]
    .map(|command| format!("{trunk} review {command}"));

    emit_paragraph(out, PREFER_THE_CLI);
    emit_fence(
        out,
        Fence {
            info: "",
            body: &commands.join("\n"),
        },
    );
    emit_paragraph(out, WHAT_THE_COMMANDS_DO);
    emit_paragraph(out, WATCH_STALE_DELAY);
}

/// The lines the agent's reply must end with, one for each comment it was asked to work.
fn emit_report_format(out: &mut String, count: usize) {
    let lines = if count == 1 { "line" } else { "lines" };

    emit_paragraph(
        out,
        &format!(
            "Answer questions and explain skips in the body of your reply, one short paragraph per comment, in the order they appear below, and identify each by the id in square brackets at the start of its heading (heading depth varies; the id is always the bracketed token right after the `#`s): the heading `#### [a1b2c3d4] src/example.rs:L10-L14 (9f3c2e1, after): open` is comment `a1b2c3d4`. `changed` means you edited code for that comment; `answered`, it asked a question or you disagreed and you replied without editing; `skipped`, you could not act on it; `noted`, it asked for nothing. End your reply with exactly {count} {lines}, one per comment in the order they appear below, plus one line naming any file you touched that no comment named, and one line reporting the check command's result:"
        ),
    );
    emit_fence(
        out,
        Fence {
            info: "",
            body: REPORT_FORMAT,
        },
    );
}

fn emit_paragraph(out: &mut String, text: &str) {
    out.push_str(text);
    out.push_str("\n\n");
}

/// `path` as one shell word: bare when every character is safe unquoted,
/// otherwise single-quoted, so an agent can paste a printed command as is.
#[must_use]
pub(crate) fn shell_word(path: &Path) -> String {
    let text = path.display().to_string();
    let safe = |c: char| c.is_ascii_alphanumeric() || "/._-+:@%,=".contains(c);

    if !text.is_empty() && text.chars().all(safe) {
        return text;
    }

    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests;
