//! The review verbs (§5.1), declared as a clap `Subcommand` so `--help`,
//! arity checking and "did you mean" on a typo all follow from the
//! declaration instead of being hand-maintained (TRUNK-182.3).
//!
//! The CLI reads the store, never the repository — repo *discovery* may touch
//! the filesystem to find and canonicalize the repo root, rendering may not.
//! Discovery must canonicalize exactly like the app
//! (`std::fs::canonicalize`) or the `repo_path` keys miss.

use crate::cli::lookup::{RepoPaths, discover_repo, visible_review, visible_thread};
use clap::Subcommand;
use std::io::Write;
use std::path::PathBuf;
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{self, reviews};
use trunk_review::types::{Channel, Delivery, ThreadState};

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

/// `--state`'s values, read through `ThreadState`'s own parser so the CLI and
/// the store cannot disagree on the set. The domain type stays free of a UI
/// framework: this is what keeps `ThreadState` from gaining a clap derive.
fn parse_state(raw: &str) -> Result<ThreadState, String> {
    raw.parse().map_err(|_: TrunkError| {
        format!("expected open, addressed, done or dismissed, not `{raw}`")
    })
}

/// Where the reply body comes from: an argv word, or stdin for multi-line
/// text an agent pipes in.
#[derive(Debug, PartialEq, Eq)]
pub enum ReplyText {
    Inline(String),
    Stdin,
}

impl ReplyText {
    /// Build from clap's `Reply` fields: `text` and `stdin` are declared
    /// `required_unless_present`/`conflicts_with` each other, so
    /// `Cli::try_parse_from` can only ever produce `(Some(_), false)` or
    /// `(None, true)`. Naming both remaining cases as an error, rather than
    /// picking `text` and discarding `stdin`, keeps a second, non-clap
    /// construction site (a test, a future caller) from silently reaching
    /// `run` with the combination clap's grammar was built to forbid.
    ///
    /// # Errors
    ///
    /// Returns a usage error when `text` and `stdin` don't disagree.
    fn from_parts(text: Option<String>, stdin: bool) -> Result<Self, TrunkError> {
        match (text, stdin) {
            (Some(text), false) => Ok(Self::Inline(text)),
            (None, true) => Ok(Self::Stdin),
            (text, stdin) => Err(TrunkError::new(
                "bad_request",
                format!(
                    "reply needs exactly one of text or --stdin, got text={text:?} stdin={stdin}"
                ),
            )),
        }
    }
}

/// Run a parsed command against the store the compiled-in identifier names,
/// writing its output through `out`.
///
/// Output is markdown; errors go to stderr with a nonzero exit and no partial
/// write (§5.1). Every verb writes through the same sink so a caller owns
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
        ReviewCmd::Guide => guide(environment, out),
        ReviewCmd::List { repo } => list(&open()?, discover_repo(repo)?, out),
        ReviewCmd::Show { id, repo } => show(&open()?, discover_repo(repo)?, &id, environment, out),
        ReviewCmd::Reply {
            id,
            text,
            stdin,
            repo,
        } => {
            let text = ReplyText::from_parts(text, stdin)?;
            reply(&open()?, discover_repo(repo)?, &id, text, out)
        }
        ReviewCmd::Address { id, commit, repo } => {
            address(&open()?, discover_repo(repo)?, &id, commit.as_deref(), out)
        }
        ReviewCmd::Watch { repo, json } => {
            crate::cli::watch::watch(&open()?, &discover_repo(repo)?, json, out)
        }
        ReviewCmd::Threads {
            review,
            state,
            json,
            repo,
        } => threads(&open()?, discover_repo(repo)?, &review, state, json, out),
        ReviewCmd::Thread { id, json, repo } => {
            thread(&open()?, discover_repo(repo)?, &id, json, out)
        }
    }
}

/// The agent guide, naming the binary that answers its commands.
fn guide(environment: &Environment, out: &mut dyn Write) -> Result<(), TrunkError> {
    let exe = trunk_review::doc::answering_binary(environment)
        .map_err(|e| TrunkError::new("io", e.to_string()))?;

    write!(out, "{}", trunk_review::guide::render(&exe))
        .map_err(|e| TrunkError::new("io", e.to_string()))
}

/// Every review visible to the agent in the repository, one per line.
fn list(
    store: &reviewdb::Store,
    canonical: PathBuf,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let listed = store.read(|conn| reviews::list(conn, &canonical))?;

    write!(out, "{}", crate::cli::render::render_list(&listed))
        .map_err(|e| TrunkError::new("io", e.to_string()))
}

/// One review visible to the agent, rendered as its full markdown document.
fn show(
    store: &reviewdb::Store,
    canonical: PathBuf,
    id: &str,
    environment: &Environment,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let review = visible_review(store, &canonical, id)?;
    let paths = RepoPaths::of(&canonical);

    let doc = trunk_review::doc::render_review_doc(
        store,
        &canonical,
        &review.id,
        Channel::Agent,
        &trunk_review::doc::Shown::Every,
        paths.workdir.as_deref(),
        &paths.repo_dir,
        environment,
    )?;
    write!(out, "{doc}").map_err(|e| TrunkError::new("io", e.to_string()))
}

/// Append an agent reply to a thread visible to the agent.
fn reply(
    store: &reviewdb::Store,
    canonical: PathBuf,
    id: &str,
    text: ReplyText,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let thread = visible_thread(store, &canonical, id)?;

    let body = match text {
        ReplyText::Inline(s) => s,
        ReplyText::Stdin => read_stdin()?,
    };
    if body.trim().is_empty() {
        return Err(TrunkError::new("bad_request", "reply text is empty"));
    }

    let now = reviewdb::now_secs();
    let reply_id = store.write(|tx| {
        reviewdb::replies::add(
            tx,
            &canonical,
            &thread.id,
            &body,
            Channel::Agent,
            Delivery::Send,
            now,
        )
    })?;

    writeln!(out, "replied to {} as agent ({reply_id})", thread.id)
        .map_err(|e| TrunkError::new("io", e.to_string()))
}

fn read_stdin() -> Result<String, TrunkError> {
    use std::io::Read;

    let mut buf = String::new();
    std::io::stdin()
        .read_to_string(&mut buf)
        .map_err(|e| TrunkError::new("io", e.to_string()))?;

    Ok(buf)
}

/// Claim a visible thread as addressed, on the agent channel.
fn address(
    store: &reviewdb::Store,
    canonical: PathBuf,
    id: &str,
    commit: Option<&str>,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let thread = visible_thread(store, &canonical, id)?;
    let commit = commit
        .map(|rev| resolve_commit(&canonical, rev))
        .transpose()?;

    // `set_state` runs `ThreadState::transition` with the agent channel — the
    // one matrix, never re-derived here (TRUNK-17). An illegal claim fails
    // naming the current state and writes nothing.
    let now = reviewdb::now_secs();
    store.write(|tx| {
        reviewdb::threads::set_state_at_commit(
            tx,
            &canonical,
            &thread.id,
            trunk_review::types::ThreadState::Addressed,
            Channel::Agent,
            commit.as_deref(),
            now,
        )
    })?;

    writeln!(out, "{} claimed as addressed", thread.id)
        .map_err(|e| TrunkError::new("io", e.to_string()))
}

/// The full oid of the commit `rev` names in the repo, so the history keeps a
/// name that a later branch move cannot change.
fn resolve_commit(repo: &std::path::Path, rev: &str) -> Result<String, TrunkError> {
    let not_found = || TrunkError::new("bad_request", format!("no commit named {rev}"));
    let repo = git2::Repository::open(repo).map_err(|e| TrunkError::new("io", e.to_string()))?;
    let object = repo.revparse_single(rev).map_err(|_| not_found())?;
    let commit = object.peel_to_commit().map_err(|_| not_found())?;
    Ok(commit.id().to_string())
}

/// A visible review's threads, optionally narrowed to one state.
fn threads(
    store: &reviewdb::Store,
    canonical: PathBuf,
    review: &str,
    state: Option<ThreadState>,
    json: bool,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let review = visible_review(store, &canonical, review)?;
    let listed = store.read(|conn| {
        trunk_review::reviewdb::threads::list_for_review(conn, &review.id, Channel::Agent)
    })?;
    let matching: Vec<_> = listed
        .into_iter()
        .filter(|t| state.is_none_or(|wanted| t.state == wanted))
        .collect();

    let rendered = if json {
        crate::cli::render::render_threads_json(&review.id, &matching)?
    } else {
        crate::cli::render::render_threads(&matching)
    };
    write!(out, "{rendered}").map_err(|e| TrunkError::new("io", e.to_string()))
}

/// One visible thread with its replies.
fn thread(
    store: &reviewdb::Store,
    canonical: PathBuf,
    id: &str,
    json: bool,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let thread = visible_thread(store, &canonical, id)?;

    // Keyed by thread id, and one id went in, so the chain is that one key's
    // value. Draining the map instead would interleave on `HashMap`'s
    // unspecified order the day a second id is passed.
    let replies = store.read(|conn| {
        trunk_review::reviewdb::replies::list_for_threads(
            conn,
            std::slice::from_ref(&thread.id),
            Channel::Agent,
        )
    })?;
    let replies = replies.get(&thread.id).cloned().unwrap_or_default();

    let rendered = if json {
        let last_action =
            store.read(|conn| trunk_review::reviewdb::threads::last_action(conn, &thread.id))?;
        crate::cli::render::render_thread_json(&thread, &replies, last_action)?
    } else {
        crate::cli::render::render_thread(store, &canonical, &thread, replies)?
    };
    write!(out, "{rendered}").map_err(|e| TrunkError::new("io", e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    /// `ReviewCmd` is a clap `Subcommand`, not a standalone `Parser`: wrap it
    /// the same way `crate::cli::Command::Review` does, so a test drives the
    /// exact grammar the binary parses.
    #[derive(Parser)]
    struct Harness {
        #[command(subcommand)]
        cmd: ReviewCmd,
    }

    fn try_parse(words: &[&str]) -> Result<ReviewCmd, clap::Error> {
        let mut argv = vec!["review"];
        argv.extend_from_slice(words);
        Harness::try_parse_from(argv).map(|h| h.cmd)
    }

    fn parse(args: &[&str]) -> ReviewCmd {
        try_parse(args).unwrap_or_else(|e| panic!("{args:?} must parse, got {e}"))
    }

    #[test]
    fn list_parses_with_and_without_a_repo() {
        assert_eq!(parse(&["list"]), ReviewCmd::List { repo: None });
        assert_eq!(
            parse(&["list", "--repo", "/tmp/r"]),
            ReviewCmd::List {
                repo: Some(PathBuf::from("/tmp/r")),
            },
        );
    }

    #[test]
    fn every_command_the_guide_spells_parses() {
        const BIN: &str = "/opt/trunk";
        let guide = trunk_review::guide::render(std::path::Path::new(BIN));
        let prefix = format!("`{BIN} review ");

        let commands: Vec<&str> = guide
            .match_indices(&prefix)
            .map(|(at, _)| {
                let rest = &guide[at + prefix.len()..];
                &rest[..rest.find('`').expect("a closing backtick")]
            })
            .collect();

        assert!(commands.len() >= 6, "found only {commands:?}");
        for command in commands {
            let args: Vec<&str> = command
                .split(' ')
                .map(|word| if word.starts_with('<') { "ID" } else { word })
                .collect();
            if let Err(e) = try_parse(&args) {
                panic!("the guide spells `{command}`, which the CLI refuses: {e}");
            }
        }
    }

    #[test]
    fn guide_parses_with_no_arguments() {
        assert_eq!(parse(&["guide"]), ReviewCmd::Guide);
    }

    #[test]
    fn threads_parses_its_review_id_and_optional_filters() {
        assert_eq!(
            parse(&["threads", "3F7K"]),
            ReviewCmd::Threads {
                review: "3F7K".to_string(),
                state: None,
                json: false,
                repo: None,
            },
        );
        assert_eq!(
            parse(&["threads", "3F7K", "--state", "open", "--json"]),
            ReviewCmd::Threads {
                review: "3F7K".to_string(),
                state: Some(ThreadState::Open),
                json: true,
                repo: None,
            },
        );
    }

    #[test]
    fn only_threads_takes_a_state_filter() {
        // A verb that does not declare --state refuses it as an unknown
        // argument, structurally: silently ignoring it would answer a
        // narrowed question with the unnarrowed result.
        for verb in [
            vec!["list", "--state", "open"],
            vec!["show", "3F7K", "--state", "open"],
            vec!["thread", "ab12", "--state", "open"],
            vec!["watch", "--state", "open"],
            vec!["address", "ab12", "--state", "open"],
        ] {
            assert!(try_parse(&verb).is_err(), "{verb:?} must refuse --state");
        }
    }

    #[test]
    fn a_flag_is_never_taken_as_a_missing_positional() {
        // `trunk review thread --json` is a forgotten id, not a request for a
        // thread named `--json`. Reading it as an id spends the store lookup
        // and answers not_found, which sends the agent hunting for an id it
        // never had.
        for args in [
            vec!["thread", "--json"],
            vec!["threads", "--json"],
            vec!["threads", "--state", "open"],
            vec!["show", "--repo", "/tmp/r"],
            vec!["address", "--repo", "/tmp/r"],
        ] {
            let err = try_parse(&args).unwrap_err();

            assert_eq!(
                err.kind(),
                clap::error::ErrorKind::MissingRequiredArgument,
                "{args:?} must read as a missing positional, got {err}",
            );
        }
    }

    #[test]
    fn threads_rejects_a_state_outside_the_matrix() {
        let err = try_parse(&["threads", "3F7K", "--state", "pending"]).unwrap_err();

        assert!(err.to_string().contains("pending"), "got {err}");
    }

    #[test]
    fn thread_parses_its_id_with_and_without_json() {
        assert_eq!(
            parse(&["thread", "ab12"]),
            ReviewCmd::Thread {
                id: "ab12".to_string(),
                json: false,
                repo: None,
            },
        );
        assert_eq!(
            parse(&["thread", "ab12", "--json", "--repo", "/tmp/r"]),
            ReviewCmd::Thread {
                id: "ab12".to_string(),
                json: true,
                repo: Some(PathBuf::from("/tmp/r")),
            },
        );
    }

    #[test]
    fn reply_takes_inline_text_or_stdin_but_not_both() {
        assert_eq!(
            parse(&["reply", "ab12", "hello"]),
            ReviewCmd::Reply {
                id: "ab12".to_string(),
                text: Some("hello".to_string()),
                stdin: false,
                repo: None,
            },
        );
        assert_eq!(
            parse(&["reply", "ab12", "--stdin"]),
            ReviewCmd::Reply {
                id: "ab12".to_string(),
                text: None,
                stdin: true,
                repo: None,
            },
        );
        assert!(
            try_parse(&["reply", "ab12"]).is_err(),
            "text or --stdin is required",
        );
        assert!(
            try_parse(&["reply", "ab12", "hello", "--stdin"]).is_err(),
            "text and --stdin are mutually exclusive",
        );
    }

    #[test]
    fn reply_text_from_parts_accepts_exactly_the_two_shapes_clap_can_produce() {
        assert_eq!(
            ReplyText::from_parts(Some("hello".to_string()), false),
            Ok(ReplyText::Inline("hello".to_string())),
        );
        assert_eq!(ReplyText::from_parts(None, true), Ok(ReplyText::Stdin));
    }

    #[test]
    fn reply_text_from_parts_refuses_the_combinations_clap_already_forbids() {
        // clap's own grammar never produces these two, but ReviewCmd::Reply's
        // fields carry no invariant of their own: a second, non-clap
        // construction site (a test, a future in-process caller) could still
        // reach here, and it must not have `text` silently win.
        assert!(ReplyText::from_parts(Some("hello".to_string()), true).is_err());
        assert!(ReplyText::from_parts(None, false).is_err());
    }
}
