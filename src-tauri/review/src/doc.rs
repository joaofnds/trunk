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
mod rules;
mod thread_section;

pub use answering_binary::answering_binary;
pub(crate) use commit_labels::CommitLabels;
pub(crate) use input::{DocThread, RenderInput};
pub(crate) use instructions::shell_word;
pub use markdown::sanitize_heading_text;
pub(crate) use rules::{
    COMMIT_OVERRIDE, FRESHNESS_RULE, GIT_READ_RULE, GIT_WRITE_BAN, PROVENANCE_RULE,
    UNCOMMITTED_DIFF, WATCH_STALE_DELAY,
};
pub use thread_section::stale_marker;

use crate::reviewdb::ids::{ReviewId, ThreadId};
use instructions::emit_header;
use thread_section::{emit_thread_section, render_thread_section};

use crate::channel::Channel;
use crate::reviewdb::replies::Reply;
use crate::reviewdb::threads::{self, Thread};
use crate::reviewdb::{Store, reviews};
use crate::target::Target;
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
    Only(&'a [ThreadId]),
}

impl Shown<'_> {
    fn holds(&self, thread_id: &ThreadId) -> bool {
        match self {
            Self::Every => true,
            Self::Only(ids) => ids.contains(thread_id),
        }
    }
}

/// Which review the document is of, and who reads it.
pub struct ReviewDoc<'a> {
    pub review_id: &'a ReviewId,
    pub reader: Channel,
    pub shown: Shown<'a>,
}

/// Where the document says the repository is, which its caller knows without this crate
/// opening it.
pub struct CheckoutPaths<'a> {
    pub workdir: Option<&'a Path>,
    pub git_dir: &'a Path,
}

impl<'a> CheckoutPaths<'a> {
    #[must_use]
    pub fn of(repo: &'a git2::Repository) -> Self {
        Self {
            workdir: repo.workdir(),
            git_dir: repo.path(),
        }
    }
}

/// The first seven characters of a commit id.
#[must_use]
pub fn short_sha(oid: &str) -> &str {
    oid.get(..7).unwrap_or(oid)
}

/// The document of a review, from its stored rows.
///
/// # Errors
///
/// Returns `not_found` when `doc` names no review, `no_threads` when it would show none, and
/// whatever the store returns when the read fails.
pub fn render_review_doc(
    store: &Store,
    canonical: &Path,
    doc: &ReviewDoc<'_>,
    checkout: &CheckoutPaths<'_>,
    environment: &Environment,
) -> Result<String, TrunkError> {
    let input = store.read(|conn| {
        let review_id = doc.review_id;
        let review = reviews::get(conn, review_id)?.ok_or_else(|| {
            TrunkError::new(Code::NotFound, format!("no review with id {review_id}"))
        })?;
        let threads = threads::list_with_replies(conn, review_id, doc.reader)?
            .into_iter()
            .filter(|(thread, _)| doc.shown.holds(&thread.id))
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
            workdir: checkout.workdir.map(Path::to_path_buf),
            repo_dir: checkout.git_dir.to_path_buf(),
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

/// The whole document, as markdown.
#[must_use]
pub(crate) fn render(session: &RenderInput) -> String {
    let threads = session.threads.iter();
    let on_current_files = threads
        .clone()
        .filter(|thread| matches!(thread.target, Target::CurrentFile { .. }));
    let on_commits = threads
        .clone()
        .filter(|thread| matches!(thread.target, Target::Commit(_)));
    let on_nothing = threads.filter(|thread| matches!(thread.target, Target::None));

    let mut out = String::new();
    emit_header(&mut out, session);
    emit_commits(&mut out, session);
    emit_anchored(&mut out, session);
    emit_section(
        &mut out,
        session,
        &Opening {
            heading: "## Comments On Current File Content",
            explanation: "Each comment below is about a file's content as it stands in the working tree, not at any commit. The line numbers are where the code sat when the comment was written; a comment marked stale pointed at code the file no longer held when the app last checked, and its excerpt is the only record of it, so read the file as it stands now. A comment about the whole file is marked stale when the app sees any edit to the file, and has no excerpt.",
        },
        on_current_files,
    );
    emit_section(
        &mut out,
        session,
        &Opening {
            heading: "## Commit-level Comments",
            explanation: "Each comment below is about a whole commit rather than a line. Run `git --no-optional-locks show <hash>` to read it, then act on the comment.",
        },
        on_commits,
    );
    emit_section(
        &mut out,
        session,
        &Opening {
            heading: "## Comments With No Target",
            explanation: "The comments below record neither a file nor a commit. Answer each from its text alone.",
        },
        on_nothing,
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
fn emit_anchored(out: &mut String, session: &RenderInput) {
    let mut groups: BTreeMap<(&str, &str), Vec<(u32, &DocThread)>> = BTreeMap::new();
    for thread in &session.threads {
        if let Target::Diff { anchor, .. } = &thread.target {
            groups
                .entry((&anchor.lines.file_path, &anchor.commit_oid))
                .or_default()
                .push((anchor.lines.start_line, thread));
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

/// What a section says before its comments.
struct Opening<'a> {
    heading: &'a str,
    explanation: &'a str,
}

fn emit_section<'a>(
    out: &mut String,
    session: &RenderInput,
    opening: &Opening<'_>,
    threads: impl Iterator<Item = &'a DocThread>,
) {
    let mut threads = threads.peekable();
    if threads.peek().is_none() {
        return;
    }

    let _ = writeln!(out, "{}\n\n{}\n", opening.heading, opening.explanation);
    for thread in threads {
        emit_thread_section(out, &session.commits, thread);
    }
}

#[cfg(test)]
mod tests;
