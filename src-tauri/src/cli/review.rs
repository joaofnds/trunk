//! The review verbs, declared as a clap `Subcommand` so `--help`, arity checking
//! and "did you mean" on a typo all follow from the declaration.
//!
//! A verb reads the store, never the repository's content. Finding the
//! repository canonicalizes its path exactly as the app does, or the paths the
//! store keys by would miss.

mod address;
mod guide;
mod json;
mod list;
pub mod output;
mod reply;
mod show;
mod thread;
mod threads;
pub mod watch;

use crate::cli::lookup::discover_repo;
use clap::Subcommand;
use output::Format;
use reply::ReplyText;
use std::io::Write;
use std::path::PathBuf;
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};
use trunk_review::reviewdb;
use trunk_review::types::ThreadState;

#[derive(Subcommand, Debug, PartialEq, Eq)]
pub enum ReviewCmd {
    /// The procedure a coding agent follows to watch these reviews and answer them
    Guide,
    /// Every review in this repository that you can read
    List {
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
    },
    /// One review in full, as the same markdown document Copy-as-markdown produces
    Show {
        /// A review id, or any unambiguous prefix of one
        id: String,
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
    },
    /// Post a reply to a thread, attributed to the agent channel
    Reply {
        /// A thread id, or any unambiguous prefix of one
        id: String,
        /// The reply body. Omit it and pass --stdin for multi-line text
        #[arg(required_unless_present = "stdin", conflicts_with = "stdin")]
        text: Option<String>,
        /// Read the reply body from stdin
        #[arg(long)]
        stdin: bool,
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
    },
    /// Claim an open thread as addressed
    Address {
        /// A thread id, or any unambiguous prefix of one
        id: String,
        /// The commit that fixes it, shown on the thread's history
        #[arg(long, value_name = "REV")]
        commit: Option<String>,
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
    },
    /// Block and stream changes to the reviews you can read
    Watch {
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
        /// Print one NDJSON event per change instead of the review id
        #[arg(long)]
        json: bool,
    },
    /// The review's threads, one line each
    Threads {
        /// A review id, or any unambiguous prefix of one
        review: String,
        /// Keep only threads in this state: open, addressed, done or dismissed
        #[arg(long, value_name = "STATE", value_parser = parse_state)]
        state: Option<ThreadState>,
        /// Print one NDJSON object per thread instead of the index lines
        #[arg(long)]
        json: bool,
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
    },
    /// One thread in full, with its replies
    Thread {
        /// A thread id, or any unambiguous prefix of one
        id: String,
        /// Print a single NDJSON object instead of markdown
        #[arg(long)]
        json: bool,
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
    },
}

/// `--state`'s values. Written here rather than as a clap derive on `ThreadState`, so the
/// domain type stays free of a UI framework.
fn parse_state(raw: &str) -> Result<ThreadState, TrunkError> {
    use ThreadState::{Addressed, Dismissed, Done, Open};

    [Open, Addressed, Done, Dismissed]
        .into_iter()
        .find(|state| state.as_str() == raw)
        .ok_or_else(|| {
            TrunkError::new(
                Code::BadRequest,
                format!("expected open, addressed, done or dismissed, not `{raw}`"),
            )
        })
}

/// Run a parsed command against the store the compiled-in identifier names,
/// writing its output through `out`.
///
/// Output is markdown, and an error leaves nothing written. Every verb writes through the same sink so a caller owns
/// process I/O at one boundary and a test can drive `watch` into a buffer
/// with no process.
///
/// # Errors
///
/// Returns whatever opening the store, resolving the repository, or the command
/// itself returns. Nothing is written on the error path.
pub fn run(
    cmd: ReviewCmd,
    identifier: &str,
    environment: &Environment,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    // Only the verbs that read or write reviews open the store, because
    // printing the guide must never create or migrate one and needs no
    // repository.
    let open = || reviewdb::open(&reviewdb::data_dir_for(identifier, environment)?);

    match cmd {
        ReviewCmd::Guide => guide::guide(environment, out),
        ReviewCmd::List { repo } => list::list(&open()?, &discover_repo(repo)?, out),
        ReviewCmd::Show { id, repo } => {
            show::show(&open()?, &discover_repo(repo)?, &id, environment, out)
        }
        ReviewCmd::Reply {
            id,
            text,
            stdin,
            repo,
        } => {
            let text = ReplyText::from_parts(text, stdin)?;
            reply::reply(&open()?, &discover_repo(repo)?, &id, text, out)
        }
        ReviewCmd::Address { id, commit, repo } => {
            address::address(&open()?, &discover_repo(repo)?, &id, commit.as_deref(), out)
        }
        ReviewCmd::Watch { repo, json } => {
            watch::watch(&open()?, &discover_repo(repo)?, Format::asked(json), out)
        }
        ReviewCmd::Threads {
            review,
            state,
            json,
            repo,
        } => threads::threads(
            &open()?,
            &discover_repo(repo)?,
            &review,
            state,
            Format::asked(json),
            out,
        ),
        ReviewCmd::Thread { id, json, repo } => thread::thread(
            &open()?,
            &discover_repo(repo)?,
            &id,
            Format::asked(json),
            out,
        ),
    }
}

#[cfg(test)]
mod tests;
