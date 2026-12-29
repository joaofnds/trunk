use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use trunk_git::branch::DeletedBranch;
use trunk_git::branch_name::BranchName;
use trunk_git::commit_id::CommitId;
use trunk_git::conflict_resolution::{MarkConfirmation, MergeBaseView};
use trunk_git::diff_stat::DiffStat;
use trunk_git::error::TrunkError;
use trunk_git::file_stat::FileStat;
use trunk_git::operation::conflict_stop::Outcome;
use trunk_git::operation::in_progress::Operation;
use trunk_git::operation::integration::Integration;
use trunk_git::operation::interactive_rebase::RebaseTodo;
use trunk_git::operation::merge::MergeBeginResult;
use trunk_git::operation::revert::RevertBeginResult;
use trunk_git::operation::sequencer::Conclusion;
use trunk_git::push_target::PushTarget;
use trunk_git::remote_name::RemoteName;
use trunk_git::search::SearchResult;
use trunk_git::staging::LineActionOutcome;
use trunk_git::tracked_files::TrackedFile;
use trunk_git::undo::CommitToUndo;
use trunk_git::worktree::BranchHold;
use trunk_review::resolution::CommentResolution;
use trunk_review::reviewdb::drafts::Draft;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::thread_state::ThreadState;

use crate::activity::UpdatePermit;
use crate::background_fetch::FetchReport;
use crate::commands::branches::RefsResponse;
use crate::commands::commit::HeadCommitMessage;
use crate::commands::diff::CommitDetail;
use crate::commands::history::GraphResponse;
use crate::commands::registry::typescript::declared_commands::{declared, names_a_window_sends};
use crate::commands::registry::typescript::typescript_types::{
    Add, KIND, TypeUse, Types, by_signature,
};
use crate::commands::review::{RepositoryReviews, ReviewContents};
use crate::commands::staging::WorkingTreeStatus;
use crate::commands::stash::StashEntry;
use crate::commands::undo::UndoResult;
use crate::file_diff::FileDiff;
use crate::file_labels::Style;
use crate::file_status::FileStatus;
use crate::fonts::FontFamily;
use crate::history::blame::BlameSettingsVersion;
use crate::history::blame::line_credit::LineCredits;
use crate::history::file_history::FileHistory;
use crate::history::file_history::line_history::LineHistory;
use crate::history::file_history::press::HistoryPress;
use crate::history::file_history::starts::FileStart;
use crate::machines::{Folder, Macs, Recent};
use crate::markdown::MarkdownDiff;
use crate::markup::Markup;
use crate::merge_editor::{MergeLineSpans, MergeSides};
use crate::preferences::TabSession;
use crate::remote::Pushed;
use crate::remote::pull::Pulled;
use crate::sharing::{State, TurnedOff};
use crate::updates::UpdateStatus;

const HEADER: &str = "\
// Written by `just command-types` from the Rust types the commands answer with. Change
// the Rust type and run it again.

import type { Markup } from \"./markup.js\";
";

const DISPATCHED_BY_HAND: [(&str, &str); 1] = [("prefs_set_tabs", NOTHING)];

/// Branded by the frontend so that no object it builds passes for rendered markup.
const WRITTEN_BY_HAND: &str = "Markup";

const NOTHING: &str = "()";
const STORED_JSON: &str = "Option<Value>";

const REPLIES: &[(&str, Add)] = by_signature![
        BlameSettingsVersion,
        BranchHold,
        BranchName,
        CommitDetail,
        CommitId,
        Conclusion,
        DeletedBranch,
        DiffStat,
        Draft,
        FetchReport,
        FileDiff,
        FileHistory,
        Folder,
        GraphResponse,
        HashMap<CommitId, DiffStat>,
        HashMap<String, CommitId>,
        HeadCommitMessage,
        HistoryPress,
        Integration,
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
        Option<CommitId>,
        Option<CommitToUndo>,
        Option<Draft>,
        Option<FetchReport>,
        Option<FileDiff>,
        Option<GraphResponse>,
        Option<MergeLineSpans>,
        Option<Operation>,
        Option<String>,
        Outcome,
        Pulled,
        PushTarget,
        Pushed,
        RebaseTodo,
        Recent,
        RefsResponse,
        RepositoryReviews,
        RevertBeginResult,
        ReviewContents,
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
        Vec<FileStat>,
        Vec<FileStatus>,
        Vec<FileStart>,
        Vec<FontFamily>,
        Vec<SearchResult>,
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

pub(super) fn written_from_the_rust_types() -> String {
    let replies = replies();
    let mut written = [HEADER, KIND].concat();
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
        let name = replies.name_of(TypeUse {
            command,
            written: &reply,
        });
        writeln!(written, "\treadonly {command}: {name};").unwrap();
    }
    written.push_str("}\n");

    written
}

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
