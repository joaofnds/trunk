//! `src/lib/command-arguments.ts`: what each command takes from the window.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::commands::{Parameter, as_the_window_writes};
use super::replies::replies;
use super::{Add, KIND, Types, assert_holds, by_signature, declared, names_a_window_sends};
use crate::activity::UpdatePermit;
use crate::blame::{Detection, IgnoreLists};
use crate::file_history::press::LineSpan;
use crate::git_path::GitPath;
use crate::merge_editor::{ConfirmedFile, MergeBaseSelection, MergeReadPurpose};
use crate::operation::commit::NewMessage;
use crate::operation::interactive_rebase::{RebasePreviewTarget, RebaseSource, RebaseTodoAction};
use crate::operation::reset::ResetMode;
use crate::preferences::TabSave;
use crate::remote::PullStrategy;
use crate::shown_hunk::ShownHunk;
use trunk_git::blob_reader::RevSpec;
use trunk_git::branch_name::BranchName;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::graph_input::RefVisibility;
use trunk_git::remote_name::RemoteName;
use trunk_git::tag_name::TagName;
use trunk_git::worktree::WorktreeRemoval;
use trunk_review::anchor::Anchor;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::ids::{ReplyId, ReviewId, ThreadId};
use trunk_review::snapshot::SnapshotKind;
use trunk_review::thread_state::ThreadState;
use ts_rs::TS;

const HEADER: &str = "\
// Written by `just command-types` from the parameters the Rust commands declare. Change
// the Rust command and run it again.
";

/// The types of the parameters Tauri fills in, which the window never sends.
const FILLED_IN: [&str; 4] = ["Activity", "AppHandle", "State", "WebviewWindow"];

/// Every type a command a window can send takes from it.
const ARGUMENTS: &[(&str, Add)] = by_signature![
    Anchor,
    BranchName,
    CommitId,
    Delivery,
    Detection,
    DiffRequestOptions,
    GitPath,
    IgnoreLists,
    LineSpan,
    Option<Anchor>,
    Option<CommitId>,
    Option<DiffRequestOptions>,
    Option<MergeBaseSelection>,
    Option<MergeReadPurpose>,
    Option<NewMessage>,
    Option<PullStrategy>,
    Option<ReviewId>,
    Option<String>,
    Option<WorktreeRemoval>,
    Option<u64>,
    Option<usize>,
    RebasePreviewTarget,
    RebaseSource,
    RefVisibility,
    RemoteName,
    ReplyId,
    ResetMode,
    RevSpec,
    ReviewId,
    ShownHunk,
    SnapshotKind,
    String,
    TagName,
    ThreadId,
    ThreadState,
    UpdatePermit,
    Vec<ConfirmedFile>,
    Vec<GitPath>,
    Vec<RebaseTodoAction>,
    Vec<ReplyId>,
    Vec<String>,
    Vec<ThreadId>,
    Vec<u32>,
    bool,
    f64,
    u32,
    u64,
    usize,
];

fn arguments() -> Types {
    let mut arguments =
        Types::naming(&[("Value", "unknown"), ("&str", "string")]).importing_from(replies());
    for (written, add) in ARGUMENTS {
        add(&mut arguments, written);
    }
    arguments
}

fn filled_in(written: &str) -> bool {
    let path = written.split('<').next().unwrap_or(written);
    let name = path.rsplit("::").next().unwrap_or(path);

    FILLED_IN.contains(&name)
}

/// The object a window sends `command` with, or `None` where the command takes nothing.
fn sent(command: &str, parameters: &[Parameter], types: &Types) -> Option<String> {
    let fields: Vec<String> = parameters
        .iter()
        .filter(|parameter| !filled_in(&parameter.written))
        .map(|parameter| {
            let optional = if parameter.written.starts_with("Option<") {
                "?"
            } else {
                ""
            };
            format!(
                "{}{optional}: {}",
                as_the_window_writes(&parameter.name),
                types.name_of(&parameter.written, command)
            )
        })
        .collect();

    (!fields.is_empty()).then(|| format!("{{ {} }}", fields.join("; ")))
}

fn sent_by_a_window(types: &Types) -> BTreeMap<&'static str, String> {
    let declared = declared();
    let mut sent: BTreeMap<&str, String> = names_a_window_sends()
        .into_iter()
        .filter_map(|name| {
            let command = declared.get(name)?;
            Some((name, sent(name, &command.parameters, types)?))
        })
        .collect();
    // Dispatched by hand, so it has no signature to read.
    sent.insert("prefs_set_tabs", TabSave::inline(&types.config));

    sent
}

fn written_from_the_rust_commands() -> String {
    let arguments = arguments();
    let mut written = HEADER.to_owned();
    let imported: Vec<&str> = arguments.imported.iter().map(String::as_str).collect();
    write!(
        written,
        "\nimport type {{ {} }} from \"./command-replies.js\";\n",
        imported.join(", ")
    )
    .unwrap();
    written.push_str(KIND);
    for declaration in arguments.declarations.values() {
        write!(written, "\nexport {declaration}\n").unwrap();
    }

    written.push_str("\nexport interface CommandArguments {\n");
    for (command, sent) in sent_by_a_window(&arguments) {
        writeln!(written, "\t{command}: {sent};").unwrap();
    }
    written.push_str("}\n");

    // The window sends lists it goes on holding, so it may send one it cannot change.
    written.replace("Array<", "ReadonlyArray<")
}

#[test]
fn the_frontend_sends_every_command_the_arguments_it_takes() {
    assert_holds("command-arguments.ts", &written_from_the_rust_commands());
}
