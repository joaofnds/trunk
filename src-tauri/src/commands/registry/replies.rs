//! `src/lib/command-replies.ts` holds the type of every command's reply, and of the error
//! one fails with, as the frontend reads it, written from the Rust types the commands
//! answer with.

#[path = "../../../tests/common/commands.rs"]
mod commands;
mod left_out;

use std::any::TypeId;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use self::commands::command_sites;
use super::{app, repository};
use crate::background_fetch::FetchReport;
use crate::commands::commit_actions::{Conclusion, RevertBeginResult};
use crate::commands::fonts::FontFamily;
use crate::commands::history::GraphResponse;
use crate::commands::interactive_rebase::{RebaseStartResult, RebaseTodo};
use crate::commands::markdown::MarkdownDiff;
use crate::commands::merge_editor::MergeBaseView;
use crate::commands::merge_editor::mark::MarkConfirmation;
use crate::commands::operation_state::MergeBeginResult;
use crate::commands::prefs::TabSession;
use crate::commands::remote::PushTarget;
use crate::commands::review::RenderedThread;
use crate::commands::staging::{DirtyCounts, LineActionOutcome};
use crate::file_history::FileHistory;
use crate::file_labels::Style;
use crate::history_press::{FileStart, HistoryPress};
use crate::line_credit::LineCredits;
use crate::line_history::LineHistory;
use crate::machines::{Folder, Macs, Recent};
use crate::markup::Markup;
use crate::sharing::{State, TurnedOff};
use crate::types::{
    CommitDetail, DeletedBranch, DiffStat, FileDiff, HeadCommitMessage, MergeLineSpans, MergeSides,
    OperationInfo, RefsResponse, StashEntry, UndoResult, WorkingTreeStatus,
};
use crate::updates::UpdateStatus;
use trunk_git::error::TrunkError;
use trunk_git::search::SearchResult;
use trunk_git::tracked_files::TrackedFile;
use trunk_git::worktree::BranchHold;
use trunk_review::resolution::CommentResolution;
use trunk_review::reviewdb::drafts::Draft;
use trunk_review::reviewdb::reviews::Review;
use trunk_review::reviewdb::snapshots::RepoSnapshots;
use trunk_review::types::SessionCommit;
use ts_rs::{Config, TS, TypeVisitor};

/// Set by `just command-replies`, never by an ordinary test recipe.
const WRITE_VAR: &str = "TRUNK_WRITE_COMMAND_REPLIES";

const HEADER: &str = "\
// Written by `just command-replies` from the Rust types the commands answer with. Change
// the Rust type and run it again.

import type { Markup } from \"./markup.js\";
";

/// What a command dispatched by hand answers with, since it has no signature to read.
const DISPATCHED_BY_HAND: [(&str, &str); 1] = [("prefs_set_tabs", NOTHING)];

/// Each reply type as the frontend reads it, with the declarations it needs there.
struct Replies {
    config: Config,
    visited: HashSet<TypeId>,
    /// The TypeScript declaration of each named type, by its name.
    declarations: BTreeMap<String, String>,
    /// What TypeScript calls each reply, by what a command's signature writes.
    names: BTreeMap<String, String>,
}

impl Replies {
    fn new() -> Self {
        Self {
            config: Config::new().with_large_int("number"),
            visited: HashSet::new(),
            declarations: BTreeMap::new(),
            names: BTreeMap::from([
                (NOTHING.to_owned(), "void".to_owned()),
                (STORED_JSON.to_owned(), "unknown".to_owned()),
            ]),
        }
    }

    fn add<T: TS + 'static>(&mut self, written: &str) {
        self.visit::<T>();
        self.names
            .insert(written.replace(' ', ""), T::name(&self.config));
    }
}

impl TypeVisitor for Replies {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if !self.visited.insert(TypeId::of::<T>()) {
            return;
        }

        if T::output_path().is_some() {
            let name = T::ident(&self.config);
            let taken = self
                .declarations
                .insert(name.clone(), T::decl(&self.config));
            assert!(
                taken.is_none(),
                "two Rust types take the name {name} in TypeScript: give one another with #[ts(rename)]"
            );
        }

        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

/// The one reply type the frontend declares itself, because it brands it so that no
/// object it builds passes for rendered markup.
const WRITTEN_BY_HAND: &str = "Markup";

/// The reply of a command that only succeeds or fails.
const NOTHING: &str = "()";

/// The reply of a command that answers with whatever JSON was stored, which its caller
/// has to look into.
const STORED_JSON: &str = "Option<Value>";

/// Adds the reply type a signature writes as its second argument.
type Add = fn(&mut Replies, &str);

macro_rules! by_signature {
    ($($reply:ty),+ $(,)?) => {
        &[$((stringify!($reply), Replies::add::<$reply> as Add)),+]
    };
}

/// Every type a command a window can send answers with.
const REPLIES: &[(&str, Add)] = by_signature![
        BranchHold,
        CommitDetail,
        Conclusion,
        DeletedBranch,
        DiffStat,
        DirtyCounts,
        Draft,
        FetchReport,
        FileHistory,
        Folder,
        GraphResponse,
        HashMap<String, DiffStat>,
        HashMap<String, String>,
        HeadCommitMessage,
        HistoryPress,
        LineActionOutcome,
        LineCredits,
        LineHistory,
        Macs,
        MarkConfirmation,
        MarkdownDiff,
        Markup,
        MergeBaseView,
        MergeBeginResult,
        MergeSides,
        OperationInfo,
        Option<Draft>,
        Option<FetchReport>,
        Option<GraphResponse>,
        Option<MergeLineSpans>,
        Option<String>,
        PushTarget,
        RebaseStartResult,
        RebaseTodo,
        Recent,
        RefsResponse,
        RepoSnapshots,
        RevertBeginResult,
        State,
        String,
        Style,
        TabSession,
        TurnedOff,
        UndoResult,
        UpdateStatus,
        Vec<CommentResolution>,
        Vec<FileDiff>,
        Vec<FileStart>,
        Vec<FontFamily>,
        Vec<RenderedThread>,
        Vec<Review>,
        Vec<SearchResult>,
        Vec<SessionCommit>,
        Vec<StashEntry>,
        Vec<String>,
        Vec<TrackedFile>,
        WorkingTreeStatus,
        bool,
        usize,
];

fn replies() -> Replies {
    let mut replies = Replies::new();
    for (written, add) in REPLIES {
        add(&mut replies, written);
    }
    replies.visit::<TrunkError>();
    replies
}

/// The reply type each command a window can send is written with, by the command.
fn replies_a_window_reads() -> BTreeMap<&'static str, String> {
    let written: HashMap<String, String> = command_sites()
        .into_iter()
        .filter_map(|site| site.declared.ok())
        .map(|command| (command.name, command.reply))
        .chain(DISPATCHED_BY_HAND.map(|(name, reply)| (name.to_owned(), reply.to_owned())))
        .collect();

    [repository::NAMES, app::NAMES]
        .concat()
        .into_iter()
        .map(|name| {
            let reply = written
                .get(name)
                .unwrap_or_else(|| panic!("no source declares {name}, which the app answers"));
            (name, reply.clone())
        })
        .collect()
}

fn written_from_the_rust_types() -> String {
    let replies = replies();
    let mut written = HEADER.to_owned();
    let declared = replies
        .declarations
        .iter()
        .filter(|(name, _)| *name != WRITTEN_BY_HAND);
    for (_, declaration) in declared {
        write!(written, "\nexport {declaration}\n").unwrap();
    }

    written.push_str("\nexport interface CommandReplies {\n");
    for (command, reply) in replies_a_window_reads() {
        let name = replies.names.get(&reply).unwrap_or_else(|| {
            panic!("{command} answers with `{reply}`, which `replies` in this file leaves out")
        });
        writeln!(written, "\t{command}: {name};").unwrap();
    }
    written.push_str("}\n");

    written
}

fn file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/lib/command-replies.ts")
}

#[expect(
    clippy::disallowed_methods,
    reason = "`just command-replies` asks for the file through it"
)]
fn write_requested() -> bool {
    std::env::var_os(WRITE_VAR).is_some()
}

#[test]
fn the_frontend_reads_every_reply_as_its_command_answers_it() {
    let written = written_from_the_rust_types();
    if write_requested() {
        std::fs::write(file(), &written).unwrap();
    }

    let held = std::fs::read_to_string(file()).unwrap();

    assert!(
        held == written,
        "src/lib/command-replies.ts no longer matches the Rust types: run `just command-replies` and fix what stops compiling"
    );
}
