pub mod activity;
mod app_identity;
mod application;
mod asset;
mod asset_protocol;
pub mod background_fetch;
mod blame;
pub mod cli;
pub mod commands;
mod completed_change;
mod data_folder;
mod desktop;
pub mod diff_stat;
#[cfg(feature = "drive")]
mod drive;
mod file_history;
#[cfg(all(feature = "drive", not(target_os = "macos")))]
compile_error!("the drive route reaches into AppKit and builds on macOS only");
#[cfg(any(feature = "drive", test))]
mod drive_key;
#[cfg(any(feature = "drive", all(test, unix)))]
mod drive_socket;
mod event;
pub mod file_diff;
mod file_labels;
pub mod file_status;
mod folder;
mod fonts;
mod git_path;
pub mod headless;
mod history_git;
mod idle;
mod launch;
pub mod machines;
#[cfg(target_os = "macos")]
mod macos_webview;
mod markdown;
mod markup;
mod menu;
pub mod merge_editor;
mod navigation;
mod off_the_runtime;
pub mod operation;
mod parallel;
mod perf_samples;
mod preferences;
mod press_turn;
#[cfg(unix)]
mod program;
pub mod remote;
pub mod remote_ops;
pub mod repo_changed;
pub mod repo_path;
pub mod serve;
mod sharing;
mod shell_env;
pub mod shown_hunk;
mod shown_lines;
mod shown_side;
pub mod state;
mod storage;
pub mod syntax;
mod tailscale;
pub mod traffic_lights;
mod updates;
pub mod user_git;
pub mod watcher;
pub mod word_spans;

pub use application::{Backend, configure, start_review_services};
pub use asset_protocol::serve_trunk_asset;
pub use trunk_git::ref_state;
pub use updates::{ReleaseSource, resume_after_update};

use trunk_git::environment::Environment;

/// The macro defines `__EMBED_INFO_PLIST`, which a binary can carry only once, so a
/// second expansion anywhere in a link unit fails. The test host takes the context from
/// here instead.
#[must_use]
pub(crate) fn context<R: tauri::Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

/// # Panics
///
/// Panics when the Tauri runtime cannot start.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[expect(clippy::disallowed_methods, reason = "the application starts here")]
    let environment = Environment::of_this_process();
    let args: Vec<String> = std::env::args().collect();

    match launch::Launch::of(&args) {
        launch::Launch::Cli(cli_args) => std::process::exit(cli::run(cli_args, &environment)),
        launch::Launch::Serve(arguments) => {
            std::process::exit(serve::run(arguments, environment, application::served))
        }
        launch::Launch::FetchForOlderTrunk => std::process::exit(1),
        launch::Launch::Gui => desktop::run(environment),
    }
}
