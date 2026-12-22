//! Pure markdown renderer for review sessions, plus the store-backed
//! assembly that feeds it.
//!
//! [`render`] and [`render_thread_section`] are pure Rust logic: take
//! `&RenderInput`, return a single `String`. They cannot use Tauri or
//! syntax highlighting, since this crate depends on neither, and they
//! never panic. No repository access at all: everything the doc
//! says comes from stored rows plus the two path facts in the input, so the CLI
//! renders it with the repo closed. All resolution failures are routed INTO the
//! returned markdown; these two NEVER return an error.
//!
//! [`render_review_doc`] is the exception: it reads a `reviewdb::Store` to
//! build the `RenderInput` those two render, and can fail (`not_found`,
//! `no_threads`, or whatever the store read returns) — still no `tauri::*`
//! and no git2 repository access, just not pure. It names the answering binary
//! through [`answering_binary`], which reads this process's path and
//! environment, the CLI's `guide` verb's source for the same fact.
//!
//! `render`/`render_thread_section` and the CLI's `thread` verb print the same
//! bytes the document carries rather than a second implementation that has to
//! agree.

mod answering_binary;
mod instructions;
mod markdown;
mod thread_section;

pub use answering_binary::answering_binary;
pub(crate) use instructions::{
    COMMIT_OVERRIDE, FRESHNESS_RULE, GIT_READ_RULE, GIT_WRITE_BAN, PROVENANCE_RULE,
    UNCOMMITTED_DIFF, WATCH_STALE_DELAY, shell_word,
};
pub use markdown::sanitize_heading_text;
pub use thread_section::{render_thread_section, stale_marker};

use instructions::emit_header;
use thread_section::{ThreadTarget, classify, emit_thread_section};

use crate::reviewdb::{Store, commits, replies, reviews, snapshots, threads};
use crate::types::{Anchor, Channel, ContentPin, ThreadState};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

/// What the renderer needs from one review.
///
/// Store-shaped: the command layer and the CLI both fill it from `reviews`, `threads`
/// and `replies` rows plus the repo paths they already hold — neither opens the
/// repository for it.
pub struct RenderInput {
    pub review_id: String,
    pub title: String,
    /// The binary answering the review verbs: [`answering_binary`] at
    /// generation time (§5.5), `Some` only for a review visible to the agent.
    /// The CLI cannot serve an unsent or archived one, so its doc omits the instructions
    /// (criterion 11). The path is the caller's fact, like the two below:
    /// the renderer stays pure.
    pub cli_binary: Option<PathBuf>,
    /// The worktree root — `None` for a bare repository, which changes the
    /// header's editing instructions.
    pub workdir: Option<PathBuf>,
    /// The repository directory itself (a bare repo's own path); names the
    /// repo when there is no worktree.
    pub repo_dir: PathBuf,
    pub commits: Vec<DocCommit>,
    pub threads: Vec<DocThread>,
    pub working_tree_snapshot: Option<String>,
    pub index_snapshot: Option<String>,
}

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

/// One `## Commits` bullet: the oid plus the subject stored at add time.
///
/// Stored, not resolved: a snapshot commit gc has collected keeps the label
/// it was added under, and the CLI needs no repository.
pub struct DocCommit {
    pub oid: String,
    pub subject: String,
}

/// One thread as the renderer wants it.
///
/// Named `Doc*` rather than `Rendered*` because the IPC payloads
/// (`commands/review.rs`) already own that prefix, and two near-identical names
/// in one crate is a defect waiting to happen.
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

/// A thread's reply as the renderer wants it — no anchor, no state: state
/// lives on the thread.
pub struct DocReply {
    pub text: String,
    pub channel: Channel,
}

/// Panic-free 7-char short SHA: returns at most the first 7 chars, never
/// panicking on a shorter input. `Option::unwrap_or` is NOT `Result::unwrap`.
#[must_use]
pub fn short_sha(oid: &str) -> &str {
    oid.get(..7).unwrap_or(oid)
}

/// `Some(label)` when `oid_str` is one of the session's synthetic snapshot
/// commits (working-tree or staged), so callers can render a clear label
/// instead of the raw epoch-stamped subject those commits carry.
fn snapshot_label(session: &RenderInput, oid_str: &str) -> Option<&'static str> {
    if session.working_tree_snapshot.as_deref() == Some(oid_str) {
        Some("(uncommitted changes in the working tree, not a real commit)")
    } else if session.index_snapshot.as_deref() == Some(oid_str) {
        Some("(staged changes, not a real commit)")
    } else {
        None
    }
}

/// Commit subject for a `## Commits` bullet or a commit-level heading. A
/// current snapshot commit gets its synthetic label; everything else renders
/// the subject stored at add time — which is what keeps a gc'd commit
/// readable — or `(no subject)` for a row from before subjects were stored.
fn commit_subject(session: &RenderInput, oid_str: &str) -> String {
    if let Some(label) = snapshot_label(session, oid_str) {
        return label.to_string();
    }

    session
        .commits
        .iter()
        .find(|c| c.oid == oid_str)
        .map(|c| c.subject.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("(no subject)")
        .to_string()
}

/// Render `review_id`'s doc from stored rows, holding what `reader` may see and
/// `shown` selects.
///
/// The CLI renders every thread for the agent, which never reads a held
/// comment, and the app renders the threads its panel shows.
///
/// `workdir` and `repo_dir` are the caller's two path facts: the app takes them from
/// its open repo, the CLI from discovery — neither reads repository content for the doc.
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
        let mut threads_with_replies = threads::list_with_replies(conn, review_id, reader)?;
        threads_with_replies.retain(|(thread, _)| shown.holds(&thread.id));
        let snapshots = snapshots::get(conn, canonical)?;

        Ok(RenderInput {
            review_id: review.id.clone(),
            title: review.title,
            // The CLI serves only the reviews visible to the agent, so only
            // their docs teach it (criterion 11). The binary at generation
            // time is §5.5's ruling: the doc names the binary that will answer.
            cli_binary: if review.visible_to_agent {
                answering_binary(environment).ok()
            } else {
                None
            },
            workdir: workdir.map(std::path::Path::to_path_buf),
            repo_dir: repo_dir.to_path_buf(),
            commits: commits::list(conn, &review.id)?
                .into_iter()
                .map(|c| DocCommit {
                    oid: c.oid,
                    subject: c.subject,
                })
                .collect(),
            threads: as_doc_threads(threads_with_replies),
            working_tree_snapshot: snapshots.working_tree_snapshot,
            index_snapshot: snapshots.index_snapshot,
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

/// The renderer's input shape: each thread with its state and its replies,
/// each carrying its channel attribution.
fn as_doc_threads(
    threads_with_replies: Vec<(threads::Thread, Vec<replies::Reply>)>,
) -> Vec<DocThread> {
    threads_with_replies
        .into_iter()
        .map(|(t, replies)| DocThread {
            id: t.id,
            text: t.text,
            state: t.state,
            stale: t.stale,
            anchor: t.anchor,
            commit_oid: t.commit_oid,
            content_pin: t.content_pin,
            whole_file: t.whole_file,
            excerpt: t.cached_excerpt,
            channel: t.channel,
            replies: replies
                .into_iter()
                .map(|r| DocReply {
                    text: r.text,
                    channel: r.channel,
                })
                .collect(),
        })
        .collect()
}

/// Top-level pure renderer.
///
/// Returns a single `String` containing the full markdown document; never panics. The
/// caller is responsible for the ≥1 thread gate — render does NOT defend
/// against zero threads (it just produces a doc with empty sections).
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
    if session.commits.is_empty() {
        return;
    }

    out.push_str("## Commits\n\nThe comments below were written while reviewing these commits. They are context for reading the excerpts, not a list of things to review on their own.\n\n");
    for member in &session.commits {
        let short = short_sha(&member.oid);
        let subject = sanitize_heading_text(&commit_subject(session, &member.oid));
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
            emit_thread_section(out, session, thread);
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
        emit_thread_section(out, session, thread);
    }
}

#[cfg(test)]
mod tests;
