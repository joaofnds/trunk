#[cfg(target_os = "macos")]
mod start;

use tauri::Manager;
use trunk_git::environment::Environment;

use crate::application::{Backend, configure};
use crate::background_fetch::BackgroundFetch;
#[cfg(feature = "drive")]
use crate::drive;
#[cfg(target_os = "macos")]
use crate::macos_webview;
use crate::state::RunningOp;
use crate::traffic_lights::TrafficLights;
use crate::updates::{self, ReleaseSource};
use crate::watcher::WatcherState;
use crate::{activity, app_identity, data_folder, machines};

pub(crate) fn run(environment: Environment) {
    #[cfg(target_os = "macos")]
    start::from_inside_the_app();

    let context = crate::context();
    if let Err(refusal) = app_identity::refuse_unknown(&context.config().identifier) {
        eprintln!("{refusal}");
        std::process::exit(1);
    }

    if let Err(refusal) =
        data_folder::refuse_the_users_own(&context.config().identifier, &environment)
    {
        eprintln!("{}", refusal.message);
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

    let app = builder
        .build(context)
        .expect("error while building tauri application");

    app.run(|app, event| match event {
        tauri::RunEvent::ExitRequested { code, api, .. }
            if code != Some(tauri::RESTART_EXIT_CODE) && !updates::allow_exit(app) =>
        {
            api.prevent_exit();
        }
        // The native macOS menu can end the loop without ExitRequested.
        tauri::RunEvent::Exit => {
            app.state::<RunningOp>().0.lock().unwrap().stop_background();
            app.state::<activity::ActivityState>()
                .finish_saves_at_exit();
            #[cfg(feature = "drive")]
            drive::let_go_at_exit();
        }
        _ => {}
    });
}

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
/// instance, so it neither hands off to a running one nor ever takes the user's
/// focus, mouse or clipboard.
#[cfg(feature = "drive")]
fn builder() -> tauri::Builder<tauri::Wry> {
    drive::stand_apart();

    tauri::Builder::default().plugin(drive::plugin())
}
