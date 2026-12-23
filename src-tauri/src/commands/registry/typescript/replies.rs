//! `src/lib/command-replies.ts`: what each command answers with, and the error one fails
//! with.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use super::{Add, Types, assert_holds, by_signature, declared, names_a_window_sends};
use crate::activity::UpdatePermit;
use crate::background_fetch::FetchReport;
use crate::blame::line_credit::LineCredits;
use crate::commands::branches::RefsResponse;
use crate::commands::commit::HeadCommitMessage;
use crate::commands::commit_actions::RevertBeginResult;
use crate::commands::commit_actions::UndoResult;
use crate::commands::diff::CommitDetail;
use crate::commands::history::GraphResponse;
use crate::commands::markdown::MarkdownDiff;
use crate::commands::review::RenderedThread;
use crate::commands::staging::{DirtyCounts, WorkingTreeStatus};
use crate::commands::stash::StashEntry;
use crate::diff_stat::DiffStat;
use crate::file_diff::FileDiff;
use crate::file_history::FileHistory;
use crate::file_history::line_history::LineHistory;
use crate::file_history::press::HistoryPress;
use crate::file_history::starts::FileStart;
use crate::file_labels::Style;
use crate::fonts::FontFamily;
use crate::machines::{Folder, Macs, Recent};
use crate::markup::Markup;
use crate::merge_editor::{MarkConfirmation, MergeBaseView, MergeLineSpans, MergeSides};
use crate::operation::Conclusion;
use crate::operation::in_progress::OperationInfo;
use crate::operation::interactive_rebase::{RebaseStartResult, RebaseTodo};
use crate::operation::merge::MergeBeginResult;
use crate::preferences::TabSession;
use crate::remote::PushTarget;
use crate::sharing::{State, TurnedOff};
use crate::updates::UpdateStatus;
use trunk_git::branch::DeletedBranch;
use trunk_git::branch_name::BranchName;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::remote_name::RemoteName;
use trunk_git::search::SearchResult;
use trunk_git::staging::LineActionOutcome;
use trunk_git::tracked_files::TrackedFile;
use trunk_git::worktree::BranchHold;
use trunk_review::commit_set::SessionCommit;
use trunk_review::resolution::CommentResolution;
use trunk_review::reviewdb::drafts::Draft;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::reviews::Review;
use trunk_review::reviewdb::snapshots::RepoSnapshots;
use trunk_review::thread_state::ThreadState;

const HEADER: &str = "\
// Written by `just command-types` from the Rust types the commands answer with. Change
// the Rust type and run it again.

import type { Markup } from \"./markup.js\";
";

/// What a command dispatched by hand answers with, since it has no signature to read.
const DISPATCHED_BY_HAND: [(&str, &str); 1] = [("prefs_set_tabs", NOTHING)];

/// The one reply type the frontend declares itself, because it brands it so that no
/// object it builds passes for rendered markup.
const WRITTEN_BY_HAND: &str = "Markup";

/// The reply of a command that only succeeds or fails.
const NOTHING: &str = "()";

/// The reply of a command that answers with whatever JSON was stored, which its caller
/// has to look into.
const STORED_JSON: &str = "Option<Value>";

/// Every type a command a window can send answers with.
const REPLIES: &[(&str, Add)] = by_signature![
        BranchHold,
        BranchName,
        CommitDetail,
        CommitId,
        Conclusion,
        DeletedBranch,
        DiffStat,
        DirtyCounts,
        Draft,
        FetchReport,
        FileHistory,
        Folder,
        GraphResponse,
        HashMap<CommitId, DiffStat>,
        HashMap<String, CommitId>,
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
        Option<CommitId>,
        Option<Draft>,
        Option<FetchReport>,
        Option<GraphResponse>,
        Option<MergeLineSpans>,
        Option<ReviewId>,
        Option<String>,
        PushTarget,
        RebaseStartResult,
        RebaseTodo,
        Recent,
        RefsResponse,
        RepoSnapshots,
        RevertBeginResult,
        ReviewId,
        State,
        String,
        Style,
        TabSession,
        TurnedOff,
        UndoResult,
        UpdatePermit,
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
        Vec<RemoteName>,
        Vec<String>,
        Vec<TrackedFile>,
        WorkingTreeStatus,
        bool,
        usize,
];

pub(super) fn replies() -> Types {
    let mut replies = Types::naming(&[(NOTHING, "void"), (STORED_JSON, "unknown")]);
    for (written, add) in REPLIES {
        add(&mut replies, written);
    }
    replies.add::<TrunkError>("TrunkError");
    replies
}

/// The reply type each command a window can send is written with, by the command.
fn replies_a_window_reads() -> BTreeMap<&'static str, String> {
    let written: HashMap<String, String> = declared()
        .into_iter()
        .map(|(name, command)| (name, command.reply))
        .chain(DISPATCHED_BY_HAND.map(|(name, reply)| (name.to_owned(), reply.to_owned())))
        .collect();

    names_a_window_sends()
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

    write_states(&mut written, "THREAD_STATES", |_| true);
    write_states(
        &mut written,
        "SETTLED_THREAD_STATES",
        ThreadState::is_settled,
    );

    written.push_str("\nexport interface CommandReplies {\n");
    for (command, reply) in replies_a_window_reads() {
        let name = replies.name_of(&reply, command);
        writeln!(written, "\t{command}: {name};").unwrap();
    }
    written.push_str("}\n");

    written
}

fn write_states(written: &mut String, name: &str, holds: impl Fn(ThreadState) -> bool) {
    let states: Vec<ThreadState> = ThreadState::ALL
        .into_iter()
        .filter(|state| holds(*state))
        .collect();
    let states = serde_json::to_string(&states).expect("a state is a word");

    writeln!(
        written,
        "\nexport const {name}: readonly ThreadState[] = {states};"
    )
    .unwrap();
}

#[test]
fn the_frontend_reads_every_reply_as_its_command_answers_it() {
    assert_holds("command-replies.ts", &written_from_the_rust_types());
}
