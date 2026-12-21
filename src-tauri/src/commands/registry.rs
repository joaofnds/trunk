//! Trunk's own commands, by which machine each acts on. A plugin registers its own, and
//! those are in neither set.
//!
//! A command reaches a handler only by being written into one of the two sets below, so
//! registering a command is classifying it. A Trunk that serves a repository to a window
//! on another machine answers the repository set and nothing else
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).
//!
//! `tests/test_classification.rs` holds every `#[tauri::command]` to exactly one set,
//! every repository command to `async fn` and to naming its repository in the arguments
//! `machines::REPOSITORY_ARGUMENTS` lists, and every `invoke_handler` to a handler from
//! this module.

use tauri::ipc::Invoke;
use tauri::{Manager, Runtime};

use crate::activity::Activity;
use crate::machines::{self, Request};

/// The name the frontend calls a command by: the last segment of its path.
macro_rules! command_name {
    ($name:ident) => {
        stringify!($name)
    };
    ($module:ident :: $($rest:ident)::+) => {
        command_name!($($rest)::+)
    };
}

/// One set of commands, as its names and the handler that answers them. Both come from
/// the one list, so a name cannot be in `NAMES` and unanswered, or answered and unnamed.
///
/// A command listed after `dispatched by hand` takes the whole `Invoke` instead of
/// carrying `#[tauri::command]`.
macro_rules! command_set {
    (
        $(#[$about:meta])*
        $set:ident:
        $($($command:ident)::+),+ $(,)?
        $(; dispatched by hand: $($($by_hand:ident)::+),+ $(,)?)?
    ) => {
        $(#[$about])*
        pub mod $set {
            /// The name of every command in the set.
            pub const NAMES: &[&str] = &[
                $(command_name!($($command)::+),)+
                $($(command_name!($($by_hand)::+),)+)?
            ];

            /// Answer a command of this set. Any other name is rejected as not found.
            pub fn handle<R: tauri::Runtime>(invoke: tauri::ipc::Invoke<R>) -> bool {
                $($(
                    if invoke.message.command() == command_name!($($by_hand)::+) {
                        return crate::$($by_hand)::+(invoke);
                    }
                )+)?
                let generated: fn(tauri::ipc::Invoke<R>) -> bool =
                    tauri::generate_handler![$(crate::$($command)::+),+];
                generated(invoke)
            }
        }
    };
}

command_set! {
    /// Commands that act on a repository and the services beside it. Each is an
    /// `async fn`, so that none runs on the thread that delivered it.
    repository:
    commands::repo::enclosing_repository,
    commands::repo::open_repo,
    commands::repo::close_repo,
    commands::repo::force_close_repo,
    commands::markdown::render_markdown_diff,
    commands::history::get_commit_graph,
    commands::history::refresh_commit_graph,
    commands::history::set_ref_visibility,
    commands::history::get_commit_stats,
    commands::history::commit_stat,
    commands::history::get_wip_diff_stats,
    commands::history::search_commits,
    commands::path_history::path_history,
    commands::blame::line_credits,
    commands::blame::blame_ignore_lists,
    commands::file_history::file_history,
    commands::file_history::list_revision_files,
    commands::file_history::line_history,
    commands::file_history::history_press,
    commands::file_history::file_history_starts,
    commands::file_history::pinned_lines,
    commands::branches::list_refs,
    commands::branches::resolve_ref,
    commands::branches::resolve_commit_hashes,
    commands::branches::checkout_branch,
    commands::branches::fast_forward_to,
    commands::branches::create_branch,
    commands::branches::checkout_remote_branch,
    commands::branches::branch_hold,
    commands::branches::commits_only_on_branch,
    commands::branches::delete_branch,
    commands::branches::restore_branch,
    commands::branches::redo_branch_delete,
    commands::branches::rename_branch,
    commands::staging::get_dirty_counts,
    commands::staging::get_status,
    commands::staging::stage_file,
    commands::staging::unstage_file,
    commands::staging::stage_files,
    commands::staging::unstage_files,
    commands::staging::stage_all,
    commands::staging::unstage_all,
    commands::staging::discard_file,
    commands::staging::discard_files,
    commands::staging::discard_all,
    commands::staging::stage_hunk,
    commands::staging::unstage_hunk,
    commands::staging::discard_hunk,
    commands::staging::stage_lines,
    commands::staging::unstage_lines,
    commands::staging::discard_lines,
    commands::commit::create_commit,
    commands::commit::amend_commit,
    commands::commit::get_head_commit_message,
    commands::commit::get_user_name,
    commands::diff::diff_unstaged,
    commands::diff::diff_staged,
    commands::diff::list_commit_files,
    commands::diff::list_compare_files,
    commands::diff::diff_compare_file,
    commands::diff::compare_stat,
    commands::diff::diff_commit_file,
    commands::diff::file_version,
    commands::diff::get_commit_detail,
    commands::diff::list_tracked_files,
    commands::diff::open_current_file,
    commands::stash::list_stashes,
    commands::stash::stash_save,
    commands::stash::stash_pop,
    commands::stash::stash_apply,
    commands::stash::stash_drop,
    commands::review::seed_review_range,
    commands::review::add_review_commit,
    commands::review::remove_review_commit,
    commands::review::list_session_commits,
    commands::review::add_thread,
    commands::review::add_current_file_thread,
    commands::review::add_commit_thread,
    commands::review::edit_thread,
    commands::review::delete_thread,
    commands::review::add_reply,
    commands::review::edit_reply,
    commands::review::delete_reply,
    commands::review::set_thread_state,
    commands::review::list_threads,
    commands::review::refresh_thread_staleness,
    commands::review::mark_replies_seen,
    commands::review::refresh_thread_ref_staleness,
    commands::review::resolve_thread_refs,
    commands::review::list_reviews,
    commands::review::create_review,
    commands::review::get_active_review,
    commands::review::set_active_review,
    commands::review::rename_review,
    commands::review::send_review,
    commands::review::delete_review,
    commands::review::archive_review,
    commands::review::unarchive_review,
    commands::review::save_draft,
    commands::review::get_draft,
    commands::review::delete_draft,
    commands::review::get_review_snapshots,
    commands::review::resolve_threads,
    commands::review::generate_review_doc,
    commands::review::ensure_review_snapshot,
    commands::review::canonical_repo_path,
    commands::commit_actions::checkout_commit,
    commands::commit_actions::create_tag,
    commands::commit_actions::delete_tag,
    commands::commit_actions::cherry_pick,
    commands::commit_actions::revert_commit_begin,
    commands::commit_actions::cherry_pick_continue,
    commands::commit_actions::cherry_pick_abort,
    commands::commit_actions::revert_continue,
    commands::commit_actions::revert_abort,
    commands::commit_actions::reset_to_commit,
    commands::commit_actions::undo_commit,
    commands::commit_actions::redo_commit,
    commands::commit_actions::check_undo_available,
    commands::commit_actions::head_oid,
    commands::remote::git_fetch,
    commands::remote::git_fetch_background,
    commands::remote::git_pull,
    commands::remote::git_push,
    commands::remote::git_push_force,
    commands::remote::git_push_publish,
    commands::remote::get_push_target,
    commands::remote::delete_remote_branch,
    commands::remote::list_remotes,
    commands::remote::push_branch,
    commands::remote::push_tag,
    commands::remote::delete_remote_tag,
    commands::remote::cancel_remote_op,
    commands::operation_state::get_operation_state,
    commands::operation_state::get_merge_message,
    commands::operation_state::merge_continue,
    commands::operation_state::merge_abort,
    commands::operation_state::rebase_continue,
    commands::operation_state::rebase_skip,
    commands::operation_state::rebase_abort,
    commands::operation_state::merge_branch_begin,
    commands::operation_state::rebase_branch,
    commands::merge_editor::get_merge_sides,
    commands::merge_editor::get_merge_base,
    commands::merge_editor::save_merge_result,
    commands::merge_editor::mark::prepare_mark_resolved,
    commands::merge_editor::mark::mark_conflicts_resolved,
    commands::interactive_rebase::get_rebase_todo,
    commands::interactive_rebase::start_interactive_rebase,
}

command_set! {
    /// Requests about the machine a server runs on, which take no repository. A window
    /// on another machine sends them before it opens any repository there.
    machine:
    commands::machine::recent_repositories,
    commands::machine::folder_entries,
}

/// The sets a server answers, and nothing else.
pub const SERVED: &[&[&str]] = &[repository::NAMES, machine::NAMES];

/// Answer a command of a set a server answers. Any other name is rejected as not
/// found.
pub fn served<R: Runtime>(invoke: Invoke<R>) -> bool {
    if machine::NAMES.contains(&invoke.message.command()) {
        return machine::handle(invoke);
    }

    repository::handle(invoke)
}

command_set! {
    /// Commands that act on the application and its window: updates, preferences, the
    /// performance log, rendering that reads no repository, its connections to other
    /// machines, and sharing this one.
    app:
    commands::updates::updates_status,
    commands::updates::updates_enable,
    commands::updates::updates_check,
    commands::updates::updates_download,
    commands::updates::updates_cancel,
    commands::updates::updates_prepare,
    commands::updates::updates_drained,
    commands::updates::updates_abort,
    commands::updates::updates_install,
    commands::updates::updates_ready,
    commands::updates::updates_resume,
    set_traffic_light_zoom,
    commands::perf::perf_append,
    commands::perf::perf_reset,
    file_labels::get_file_label_style,
    commands::fonts::list_fonts,
    commands::prefs::prefs_get,
    commands::prefs::prefs_set,
    commands::prefs::prefs_open_tabs,
    commands::markdown::render_comment_preview,
    commands::merge_editor::highlight_merge_output,
    machines::list_macs,
    machines::machine_folder,
    machines::machine_recent_repositories,
    machines::reconnect_machine,
    commands::sharing::sharing_state,
    commands::sharing::sharing_turn_on,
    commands::sharing::sharing_turn_off,
    commands::sharing::sharing_open_login_items,
    ; dispatched by hand:
    commands::prefs::prefs_set_tabs,
}

/// Answer a command from the set that names it. A name in neither set is rejected as
/// not found.
///
/// A repository command whose path names a repository on another machine is answered
/// by that machine, once it is admitted as a command answered here is, so none reaches
/// a machine during update preparation.
pub fn handle<R: Runtime>(invoke: Invoke<R>) -> bool {
    if !repository::NAMES.contains(&invoke.message.command()) {
        return app::handle(invoke);
    }
    let Some(request) = Request::of(invoke.message.command(), invoke.message.payload()) else {
        return repository::handle(invoke);
    };

    let Invoke {
        message, resolver, ..
    } = invoke;
    match Activity::for_invoke(&message, message.command()) {
        Ok(activity) => {
            machines::forward(
                message.webview().app_handle().clone(),
                request,
                activity,
                resolver,
            );
        }
        Err(refused) => resolver.invoke_error(refused),
    }
    true
}
