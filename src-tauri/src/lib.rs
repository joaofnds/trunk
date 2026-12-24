pub mod activity;
mod app_identity;
mod application;
mod asset;
mod asset_protocol;
pub mod background_fetch;
mod blame;
mod boundary;
pub mod cli;
pub mod commands;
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
pub mod events;
pub mod fetch_worker;
pub mod file_diff;
mod file_labels;
mod folder;
mod fonts;
pub mod git_path;
pub mod headless;
mod idle;
pub mod launch;
pub mod machines;
#[cfg(target_os = "macos")]
mod macos_webview;
mod markup;
mod menu;
pub mod merge_editor;
mod navigation;
pub mod operation;
mod parallel;
mod perf_samples;
mod preferences;
mod press_turn;
pub mod remote;
pub mod remote_ops;
pub mod serve;
pub mod sharing;
pub mod shell_env;
pub mod shown_hunk;
mod shown_lines;
mod shown_side;
pub mod state;
mod storage;
pub mod syntax;
pub mod tailscale;
pub mod traffic_lights;
mod updates;
pub mod user_git;
pub mod watcher;
pub mod word_spans;

pub use application::{Backend, configure};
pub use asset_protocol::serve_trunk_asset;
pub use trunk_git::ref_state;
pub use updates::{ReleaseSource, resume_after_update};

use trunk_git::environment::Environment;

/// The application's real `Context`: the config, the bundled assets and the capability
/// set from `capabilities/default.json`.
///
/// The macro behind it defines `__EMBED_INFO_PLIST`, which a binary can carry only
/// once, so a second expansion anywhere in a link unit fails; the test host takes the
/// context from here instead.
#[must_use]
pub fn context<R: tauri::Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

/// Run an isolated fetch worker, the `trunk` CLI, the server, or the desktop application.
///
/// # Panics
///
/// Panics when libgit2 cannot initialize or the Tauri runtime cannot start.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if fetch_worker::run_if_worker() {
        return;
    }
    // git2's HTTPS initialization probes certificate locations and sets process
    // environment on Linux. Complete it before Tauri starts its worker threads.
    drop(git2::Config::new().expect("initialize libgit2 before starting the application"));
    #[expect(clippy::disallowed_methods, reason = "the application starts here")]
    let environment = Environment::of_this_process();
    let args: Vec<String> = std::env::args().collect();

    match launch::Launch::of(&args) {
        launch::Launch::Cli(cli_args) => std::process::exit(cli::run(cli_args, &environment)),
        launch::Launch::Serve(arguments) => {
            std::process::exit(serve::run(arguments, environment, application::served))
        }
        launch::Launch::Gui => desktop::run(environment),
    }
}
