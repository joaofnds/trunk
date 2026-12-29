//! The app's tests against real repositories and real processes, in one program.
//!
//! Every program under `tests/` links the whole app again after each edit beneath it, so a
//! new subject is a module here. `windows` holds what Windows CI runs, since much of what
//! is here needs Unix, and builds to nothing elsewhere.

mod background_fetch;
mod bare_flags;
mod chain_steps;
mod classification;
mod cli;
#[path = "../common/commands.rs"]
mod commands;
mod commit;
#[path = "../common/mod.rs"]
mod common;
mod conflict_words;
mod crate_layering;
mod diff;
mod doctest_guard;
mod git_words;
mod history;
mod host;
mod import_order;
mod machines;
mod module_layering;
mod paragraph_breaks;
mod paths_kept_as_text;
mod reading_order;
mod remote;
mod remote_driver;
mod reviews;
mod serve;
mod serve_session;
mod shipped_code;
mod swappable_arguments;
mod test_programs;
mod unclear_names;
mod undeclared_sources;
mod unexplained_panics;
mod unnamed_numbers;
mod update_activity;
mod watcher;
mod workflows;
