//! The application the user opens: a window on the desktop, started and ended.

use tauri::Manager;
use trunk_git::environment::Environment;

use crate::application::{Backend, configure};
use crate::background_fetch::BackgroundFetch;
#[cfg(feature = "drive")]
use crate::drive;
#[cfg(target_os = "macos")]
use crate::macos_webview;
use crate::traffic_lights::TrafficLights;
use crate::updates::{self, ReleaseSource};
use crate::watcher::WatcherState;
use crate::{activity, app_identity, machines};

/// Build and start the GUI application. Never returns. Exits before starting
/// when the build carries an identifier Trunk does not run under.
///
/// # Panics
///
/// Panics when the Tauri runtime cannot start.
pub fn run(environment: Environment) {
    let context = crate::context();
    if let Err(refusal) = app_identity::refuse_unknown(&context.config().identifier) {
        eprintln!("{refusal}");
        std::process::exit(1);
    }
    let builder = configure(
        builder(),
        Backend {
            environment,
            watcher: WatcherState::default(),
            traffic_lights: TrafficLights::default(),
            background_fetch: BackgroundFetch::default(),
            releases: ReleaseSource::default(),
        },
        machines::Deadline::by_the_clock(),
    )
    .plugin(tauri_plugin_clipboard_manager::init());
    #[cfg(target_os = "macos")]
    let (builder, context) = macos_webview::configure_main_window(builder, context);

    #[allow(unused_mut)]
    let mut app = builder
        .build(context)
        .expect("error while building tauri application");

    // tao asks to activate the app once it has launched, and macOS grants that
    // whenever the process that started the drive instance is frontmost. A policy
    // that prohibits activation, set before the launch, keeps the user's focus.
    #[cfg(feature = "drive")]
    app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
    app.run(|app, event| match event {
        tauri::RunEvent::ExitRequested { code, api, .. }
            if code != Some(tauri::RESTART_EXIT_CODE) && !updates::allow_exit(app) =>
        {
            api.prevent_exit();
        }
        // The native macOS menu can end the loop without ExitRequested.
        tauri::RunEvent::Exit => {
            app.state::<activity::ActivityState>()
                .finish_preference_saves_at_exit();
            #[cfg(feature = "drive")]
            drive::discard_at_exit();
        }
        _ => {}
    });
}

/// The shipped app hands a second launch to the running one.
#[cfg(not(feature = "drive"))]
fn builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }))
}

/// A drive instance runs beside the user's own Trunk and every other drive
/// instance, so it neither hands off to a running one nor takes focus at launch.
#[cfg(feature = "drive")]
fn builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .activate_ignoring_other_apps(false)
        .plugin(drive::plugin())
}
