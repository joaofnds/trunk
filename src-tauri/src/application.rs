#[cfg(test)]
pub(crate) mod fixture;
mod served;
mod setup;

use std::sync::Mutex;

use tauri::Manager;
use trunk_git::environment::Environment;

pub(crate) use served::served;
pub use setup::start_review_services;
pub(crate) use setup::{set_up, start_repository_services};

use crate::background_fetch::BackgroundFetch;
use crate::file_diff::CurrentSourceCache;
use crate::markdown::MarkdownDiffCache;
use crate::state::{
    CommitStatsCache, GraphCache, PublishedGraphs, RefVisibilityState, RepoState, ReviewStoreState,
    RunningOp, StoreSlot, SweptRepos,
};
use crate::traffic_lights::{self, TrafficLights};
use crate::updates::{self, ReleaseSource};
use crate::watcher::WatcherState;
use crate::{
    activity, asset_protocol, commands, file_labels, history, machines, navigation, preferences,
};

/// `tauri_plugin_single_instance` stays out because it binds a per-identifier socket that
/// parallel test hosts would fight over.
///
/// `tauri_plugin_clipboard_manager` stays out because its `setup` calls
/// `arboard::Clipboard::new()` inside `Builder::build()`, which costs 9-17 s per process
/// outside a bundled app.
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
    /// Every host registers state here, so a command's state cannot be present in one
    /// and missing in another. `start_repository_services` adds the review poll once
    /// the data directory is known.
    pub(crate) fn manage_on<R: tauri::Runtime>(
        self,
        builder: tauri::Builder<R>,
    ) -> tauri::Builder<R> {
        builder
            .manage(self.environment)
            .manage(RepoState(Mutex::default()))
            .manage(PublishedGraphs::new(GraphCache::default()))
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
            .manage(MarkdownDiffCache::default())
            .manage(CurrentSourceCache::default())
            .manage(history::blame::RememberedBlames::default())
            .manage(activity::ActivityState::default())
            .manage(updates::UpdateState::default())
            .manage(self.releases)
            .manage(self.background_fetch)
    }
}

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
