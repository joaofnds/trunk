//! The application, apart from the runtime it runs on: its plugins, its window's hooks,
//! the state its commands read and the commands themselves.

mod served;
mod setup;

use std::sync::Mutex;

use tauri::Manager;
use trunk_git::environment::Environment;

pub use served::served;
pub use setup::{set_up, start_repository_services};

use crate::background_fetch::BackgroundFetch;
use crate::file_diff::CurrentSourceCache;
use crate::state::{
    CommitCache, CommitStatsCache, GraphCache, RefVisibilityState, RepoState, ReviewStoreState,
    RunningOp, StoreSlot, SweptRepos,
};
use crate::traffic_lights::{self, TrafficLights};
use crate::updates::{self, ReleaseSource};
use crate::watcher::WatcherState;
use crate::{
    activity, asset_protocol, blame, commands, file_labels, machines, navigation, preferences,
};

/// The whole application except the runtime it runs on and two plugins: plugins, the
/// asset protocol, the window and menu setup, every managed state and the command list.
///
/// The test host builds the same application on `MockRuntime`.
///
/// `tauri_plugin_single_instance` stays out because it binds a per-identifier
/// socket that parallel hosts would fight over. `tauri_plugin_clipboard_manager`
/// stays out because its `setup` calls `arboard::Clipboard::new()` from inside
/// `Builder::build()`, which costs 9-17 s per process outside a bundled app.
///
/// `connecting` is when a try at connecting to another machine has had its time, which a
/// test host says itself.
///
/// # Panics
///
/// Panics when a managed state of the same type is already registered, or when
/// a plugin fails to initialize.
pub fn configure<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    backend: Backend,
    connecting: machines::Deadline,
) -> tauri::Builder<R> {
    let other_machines = machines::Settings::from_environment(
        |name| backend.environment.text(name),
        std::path::Path::is_file,
    );

    backend
        .manage_on(shell(builder))
        .manage(machines::Machines::new(other_machines, connecting))
        .invoke_handler(commands::registry::handle)
}

/// The parts of the application's state that each host of it chooses.
///
/// The hosts are the desktop application, a session of the server, and the test hosts.
/// `Builder::manage` panics on a duplicate type, so a host cannot replace a part
/// afterwards.
pub struct Backend {
    pub environment: Environment,
    pub watcher: WatcherState,
    pub traffic_lights: TrafficLights,
    pub background_fetch: BackgroundFetch,
    pub releases: ReleaseSource,
}

impl Backend {
    /// Register the state a command can be injected with, apart from the review poll,
    /// which `start_repository_services` adds once the data directory is known. Every
    /// host registers it here, so a command's state cannot be present in one and missing
    /// in another.
    pub fn manage_on<R: tauri::Runtime>(self, builder: tauri::Builder<R>) -> tauri::Builder<R> {
        builder
            .manage(self.environment)
            .manage(RepoState(Mutex::default()))
            .manage(CommitCache::new(GraphCache::default()))
            .manage(CommitStatsCache(Mutex::default()))
            .manage(RunningOp(Mutex::default()))
            .manage(self.watcher)
            .manage(self.traffic_lights)
            .manage(ReviewStoreState(StoreSlot::default()))
            .manage(SweptRepos::default())
            .manage(RefVisibilityState::default())
            .manage(trunk_git::branch::Deletions::default())
            .manage(preferences::Preferences::default())
            .manage(file_labels::FileLabels::default())
            .manage(commands::markdown::MarkdownDiffCache::default())
            .manage(CurrentSourceCache::default())
            .manage(blame::RememberedBlames::default())
            .manage(activity::ActivityState::default())
            .manage(updates::UpdateState::default())
            .manage(self.releases)
            .manage(self.background_fetch)
    }
}

/// What the application is to the person at its window: the plugins, the asset
/// protocol, the window-event hook and the setup that builds the menu.
fn shell<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(navigation::guard());
    // A drive instance keeps no window state: a restored frame would put its
    // window in front of the user's, and parallel instances would share one file.
    #[cfg(not(feature = "drive"))]
    let builder = builder.plugin(tauri_plugin_window_state::Builder::new().build());
    builder
        .register_asynchronous_uri_scheme_protocol("trunk-asset", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let uri = request.uri().to_string();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(asset_protocol::serve_trunk_asset(&app, &uri));
            });
        })
        // Live resize is handled flicker-free by the NSWindowDidResize observer
        // (see `traffic_lights`); this covers the other title-bar relayouts:
        // appearance change and monitor-to-monitor scale changes.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
                && !updates::allow_exit(window.app_handle())
            {
                api.prevent_close();
            }
            traffic_lights::reposition_on(window, event);
        })
        .setup(set_up)
}
