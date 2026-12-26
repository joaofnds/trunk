//! The app's tests against real repositories and real processes, in one program.
//!
//! Every program under `tests/` links the whole app again after each edit beneath it, so a
//! new subject is a module here. `test_merge_editor` and
//! `test_current_file_links_windows` stay programs of their own because Windows CI builds
//! them, and much of what is here needs Unix.

mod background_fetch;
mod branches;
mod classification;
mod cli;
#[path = "../common/commands.rs"]
mod commands;
mod commit;
mod commit_actions;
#[path = "../common/mod.rs"]
mod common;
mod crate_layering;
mod diff;
mod doctest_guard;
mod early_returns;
mod harness_smoke;
mod history;
mod host;
mod interactive_rebase;
mod machines;
mod module_layering;
mod operation_state;
mod remote;
mod remote_driver;
mod repo;
mod repository;
mod review_archive;
mod review_batch;
mod review_commits;
mod review_driver;
mod review_emit;
mod review_excerpt;
mod review_follow;
mod review_history;
mod reviewdb;
mod serve;
mod serve_session;
mod shipped_code;
mod staging;
mod stash;
mod swappable_arguments;
mod update_activity;
mod watcher;
mod workdir_snapshot_read_only;
mod workflows;
