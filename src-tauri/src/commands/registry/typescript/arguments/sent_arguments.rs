use std::collections::BTreeMap;
use std::fmt::Write as _;

use trunk_git::branch_name::BranchName;
use trunk_git::checkout::EditsInTheWay;
use trunk_git::commit_id::CommitId;
use trunk_git::conflict_resolution::{ConfirmedFile, MergeBaseSelection, MergeReadPurpose};
use trunk_git::diff::DiffRequestOptions;
use trunk_git::git_path::GitPath;
use trunk_git::graph_input::RefVisibility;
use trunk_git::line_span::LineSpan;
use trunk_git::object_id::ObjectId;
use trunk_git::operation::commit::NewMessage;
use trunk_git::operation::interactive_rebase::{
    RebasePreviewTarget, RebaseSource, RebaseTodoAction,
};
use trunk_git::operation::reset::ResetMode;
use trunk_git::ref_name::RefName;
use trunk_git::remote_name::RemoteName;
use trunk_git::rev_spec::RevSpec;
use trunk_git::shown_hunk::ShownHunk;
use trunk_git::tag_name::TagName;
use trunk_git::worktree::WorktreeRemoval;
use trunk_review::anchor::Anchor;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::drafts::Draft;
use trunk_review::reviewdb::ids::{ReplyId, ReviewId, ThreadId};
use trunk_review::snapshot::SnapshotKind;
use trunk_review::thread_state::ThreadState;
use ts_rs::TS as _;

use crate::activity::UpdatePermit;
use crate::commands::registry::typescript::answered_replies::replies;
use crate::commands::registry::typescript::commands::Parameter;
use crate::commands::registry::typescript::declared_commands::{declared, names_a_window_sends};
use crate::commands::registry::typescript::read_only::read_only;
use crate::commands::registry::typescript::typescript_types::{
    Add, KIND, TypeUse, Types, by_signature,
};
use crate::history::blame::{Detection, IgnoreLists};
use crate::preferences::TabSave;
use crate::remote::PullStrategy;
use crate::repo_path::RepoPath;
use crate::state::GraphRevision;

const HEADER: &str = "\
// Written by `just command-types` from the parameters the Rust commands declare. Change
// the Rust command and run it again.
";

const FILLED_IN: [&str; 4] = ["Activity", "AppHandle", "State", "WebviewWindow"];

const ARGUMENTS: &[(&str, Add)] = by_signature![
    Anchor,
    BranchName,
    CommitId,
    Delivery,
    Detection,
    DiffRequestOptions,
    Draft,
    EditsInTheWay,
    GitPath,
    GraphRevision,
    IgnoreLists,
    LineSpan,
    MergeBaseSelection,
    MergeReadPurpose,
    ObjectId,
    Option<CommitId>,
    Option<GitPath>,
    Option<GraphRevision>,
    Option<ObjectId>,
    Option<NewMessage>,
    Option<PullStrategy>,
    Option<ReviewId>,
    Option<String>,
    Option<WorktreeRemoval>,
    Option<usize>,
    RebasePreviewTarget,
    RebaseSource,
    RefName,
    RefVisibility,
    RemoteName,
    ReplyId,
    RepoPath,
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

pub(super) fn written_from_the_rust_commands() -> String {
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
        writeln!(written, "\treadonly {command}: {sent};").unwrap();
    }
    written.push_str("}\n");

    written
}

fn arguments() -> Types {
    let mut arguments =
        Types::naming(&[("Value", "unknown"), ("&str", "string")]).importing_from(replies());
    for (written, add) in ARGUMENTS {
        add(&mut arguments, written);
    }

    arguments
}

fn sent(command: &str, parameters: &[Parameter], types: &Types) -> Option<String> {
    let fields: Vec<String> = parameters
        .iter()
        .filter(|parameter| !filled_in(&parameter.written))
        .map(|parameter| {
            format!(
                "readonly {}: {}",
                as_the_window_writes(&parameter.name),
                types.name_of(TypeUse {
                    command,
                    written: &parameter.written,
                })
            )
        })
        .collect();

    (!fields.is_empty()).then(|| format!("{{ {} }}", fields.join("; ")))
}

fn filled_in(written: &str) -> bool {
    let path = written.split('<').next().unwrap_or(written);
    let name = path.rsplit("::").next().unwrap_or(path);

    FILLED_IN.contains(&name)
}

fn as_the_window_writes(parameter: &str) -> String {
    let mut words = parameter.split('_');
    let first = words.next().unwrap_or_default().to_string();

    words.fold(first, |written, word| {
        let (initial, rest) = word.split_at(word.len().min(1));
        written + &initial.to_uppercase() + rest
    })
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
    sent.insert("prefs_set_tabs", read_only(&TabSave::inline(&types.config)));

    sent
}
