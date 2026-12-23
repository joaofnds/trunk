//! The review document: one review as the markdown an agent is handed.
//!
//! [`render_review_doc`] and [`render_thread_doc`] read a review's stored rows,
//! and [`render`] turns them into text without the repository, so the CLI prints
//! the same document with the repository closed. What a row lacks is said in the
//! text rather than returned as an error.

mod answering_binary;
mod commit_labels;
mod input;
mod instructions;
mod markdown;
mod thread_section;

pub use answering_binary::answering_binary;
pub use commit_labels::CommitLabels;
pub use input::{DocReply, DocThread, RenderInput};
pub(crate) use instructions::{
    COMMIT_OVERRIDE, FRESHNESS_RULE, GIT_READ_RULE, GIT_WRITE_BAN, PROVENANCE_RULE,
    UNCOMMITTED_DIFF, WATCH_STALE_DELAY, shell_word,
};
pub use markdown::sanitize_heading_text;
pub use thread_section::stale_marker;

use instructions::emit_header;
use thread_section::{ThreadTarget, classify, emit_thread_section, render_thread_section};

use crate::reviewdb::replies::Reply;
use crate::reviewdb::threads::{self, Thread};
use crate::reviewdb::{Store, reviews};
use crate::types::Channel;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

/// Which of the review's threads the document holds.
pub enum Shown<'a> {
    /// Every thread the reader may see: the agent's document through the CLI.
    Every,
    /// Only the threads with these ids: the app copies what its panel shows.
    Only(&'a [String]),
}

impl Shown<'_> {
    fn holds(&self, thread_id: &str) -> bool {
        match self {
            Self::Every => true,
            Self::Only(ids) => ids.iter().any(|id| id == thread_id),
        }
    }
}

/// Panic-free 7-char short SHA: returns at most the first 7 chars, never
/// panicking on a shorter input.
#[must_use]
pub fn short_sha(oid: &str) -> &str {
    oid.get(..7).unwrap_or(oid)
}

/// Render `review_id`'s doc from stored rows, holding what `reader` may see and
/// `shown` selects.
///
/// The CLI renders every thread for the agent, which never reads a held
/// comment, and the app renders the threads its panel shows.
///
/// `workdir` and `repo_dir` are the caller's two path facts: the app takes them from
/// its open repo, the CLI from discovery, and neither reads repository content for the doc.
///
/// The zero-thread gate lives here, not in `render`: that pure renderer
/// assumes >= 1 and has no defensive branch.
///
/// Markdown injection in thread text is a DELIBERATE non-mitigation. The
/// recipient is an AI coding agent; escaping a user's fence or heading would
/// hide signal the reviewer intentionally put there. Do not add escaping.
///
/// # Errors
///
/// Returns `not_found` when `review_id` names no review, and whatever the
/// store returns when the read fails.
pub fn render_review_doc(
    store: &Store,
    canonical: &Path,
    review_id: &str,
    reader: Channel,
    shown: &Shown,
    workdir: Option<&Path>,
    repo_dir: &Path,
    environment: &Environment,
) -> Result<String, TrunkError> {
    let input = store.read(|conn| {
        let review = reviews::get(conn, review_id)?.ok_or_else(|| {
            TrunkError::new(Code::NotFound, format!("no review with id {review_id}"))
        })?;
        let threads = threads::list_with_replies(conn, review_id, reader)?
            .into_iter()
            .filter(|(thread, _)| shown.holds(&thread.id))
            .map(|(thread, replies)| DocThread::new(thread, replies))
            .collect();
        let cli_binary = if review.visible_to_agent {
            answering_binary(environment).ok()
        } else {
            None
        };

        Ok(RenderInput {
            commits: CommitLabels::read(conn, canonical, &review.id)?,
            review_id: review.id,
            title: review.title,
            cli_binary,
            workdir: workdir.map(Path::to_path_buf),
            repo_dir: repo_dir.to_path_buf(),
            threads,
        })
    })?;

    if input.threads.is_empty() {
        return Err(TrunkError::new(
            Code::NoThreads,
            "Generate requires at least one thread in the review",
        ));
    }

    Ok(render(&input))
}

/// Render one thread as the whole document would, from stored rows.
///
/// # Errors
///
/// Returns whatever the store returns when the read fails.
pub fn render_thread_doc(
    store: &Store,
    canonical: &Path,
    thread: Thread,
    replies: Vec<Reply>,
) -> Result<String, TrunkError> {
    let commits = store.read(|conn| CommitLabels::read(conn, canonical, &thread.review_id))?;

    Ok(render_thread_section(
        &commits,
        &DocThread::new(thread, replies),
    ))
}

/// Top-level pure renderer.
///
/// Returns a single `String` containing the full markdown document; never panics. The
/// caller checks there is at least one thread. With none, this produces a doc with
/// empty sections.
pub fn render(session: &RenderInput) -> String {
    let targets: Vec<ThreadTarget> = session.threads.iter().map(classify).collect();
    let current_files = targets
        .iter()
        .filter(|target| matches!(target, ThreadTarget::CurrentFile { .. }));
    let commit_levels = targets
        .iter()
        .filter(|target| matches!(target, ThreadTarget::CommitLevel { .. }));
    let no_targets = targets
        .iter()
        .filter(|target| matches!(target, ThreadTarget::NoTarget { .. }));

    let mut out = String::new();
    emit_header(&mut out, session);
    emit_commits(&mut out, session);
    emit_anchored(&mut out, session, &targets);
    emit_section(
        &mut out,
        session,
        "## Comments On Current File Content",
        "Each comment below is about a file's content as it stands in the working tree, not at any commit. The line numbers are where the code sat when the comment was written; a comment marked stale pointed at code the file no longer held when the app last checked, and its excerpt is the only record of it, so read the file as it stands now. A comment about the whole file is marked stale when the app sees any edit to the file, and has no excerpt.",
        current_files,
    );
    emit_section(
        &mut out,
        session,
        "## Commit-level Comments",
        "Each comment below is about a whole commit rather than a line. Run `git --no-optional-locks show <hash>` to read it, then act on the comment.",
        commit_levels,
    );
    emit_section(
        &mut out,
        session,
        "## Comments With No Target",
        "The comments below record neither a file nor a commit. Answer each from its text alone.",
        no_targets,
    );
    out.push_str(
        "--- End of comments. Do the work described at the top of this document, then reply with the report described there.\n",
    );

    out
}

fn emit_commits(out: &mut String, session: &RenderInput) {
    if session.commits.commits.is_empty() {
        return;
    }

    out.push_str("## Commits\n\nThe comments below were written while reviewing these commits. They are context for reading the excerpts, not a list of things to review on their own.\n\n");
    for member in &session.commits.commits {
        let short = short_sha(&member.oid);
        let subject = sanitize_heading_text(session.commits.subject(&member.oid));
        let _ = writeln!(out, "- {short} -- {subject}");
    }
    out.push('\n');
}

/// The comments on a commit's code, under a heading for each file and commit and in line
/// order within it.
fn emit_anchored(out: &mut String, session: &RenderInput, targets: &[ThreadTarget]) {
    let mut groups: BTreeMap<(&str, &str), Vec<(u32, &ThreadTarget)>> = BTreeMap::new();
    for target in targets {
        if let ThreadTarget::Anchored { anchor, .. } = target {
            groups
                .entry((&anchor.file_path, &anchor.commit_oid))
                .or_default()
                .push((anchor.start_line, target));
        }
    }
    if groups.is_empty() {
        return;
    }

    out.push_str("## Anchored Comments\n\n");
    for ((file_path, commit_oid), mut threads) in groups {
        let file_path = sanitize_heading_text(file_path);
        let _ = writeln!(out, "### {file_path} ({})\n", short_sha(commit_oid));
        threads.sort_by_key(|(start_line, _)| *start_line);
        for (_, thread) in threads {
            emit_thread_section(out, &session.commits, thread);
        }
    }
}

fn emit_section<'a>(
    out: &mut String,
    session: &RenderInput,
    heading: &str,
    explanation: &str,
    threads: impl Iterator<Item = &'a ThreadTarget<'a>>,
) {
    let mut threads = threads.peekable();
    if threads.peek().is_none() {
        return;
    }

    let _ = writeln!(out, "{heading}\n\n{explanation}\n");
    for thread in threads {
        emit_thread_section(out, &session.commits, thread);
    }
}

#[cfg(test)]
mod tests;
