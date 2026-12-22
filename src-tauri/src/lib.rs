pub mod activity;
mod app_identity;
mod asset;
pub mod background_fetch;
pub mod blame;
pub mod boundary;
pub mod cli;
pub mod commands;
#[cfg(feature = "drive")]
mod drive;
pub mod file_history;
pub mod history_press;
#[cfg(all(feature = "drive", not(target_os = "macos")))]
compile_error!("the drive route reaches into AppKit and builds on macOS only");
#[cfg(any(feature = "drive", all(test, unix)))]
mod drive_socket;
pub mod events;
pub mod fetch_worker;
mod file_labels;
pub mod headless;
mod idle;
pub mod launch;
pub mod line_credit;
pub mod line_history;
pub mod machines;
#[cfg(target_os = "macos")]
mod macos_traffic_lights;
#[cfg(target_os = "macos")]
mod macos_webview;
mod markup;
pub mod tailscale;
pub use trunk_git::ref_state;
mod parallel;
pub mod remote_ops;
pub mod serve;
pub mod sharing;
pub mod shell_env;
pub mod state;
mod storage;
pub mod syntax;
pub mod types;
mod updates;
pub mod user_git;
pub use updates::ReleaseSource;
pub mod watcher;
pub mod word_spans;

use std::sync::Mutex;

use state::{
    CommitCache, CommitStatsCache, GraphCache, RepoState, ReviewStoreState, RunningOp, StoreSlot,
    TrafficLights,
};
use tauri::Emitter;
use tauri::Manager;
use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use trunk_git::environment::Environment;
use watcher::WatcherState;

/// Report the current webview zoom so the macOS traffic lights (fixed on-screen
/// size) stay centered in the zoom-scaled top bar.
#[tauri::command]
fn set_traffic_light_zoom<R: tauri::Runtime>(
    _activity: activity::Activity,
    window: tauri::WebviewWindow<R>,
    zoom: f64,
    traffic_lights: tauri::State<'_, TrafficLights>,
) {
    if !traffic_lights.enabled {
        return;
    }

    #[cfg(target_os = "macos")]
    {
        macos_traffic_lights::set_zoom(zoom);
        if let Ok(ns_window) = window.ns_window() {
            macos_traffic_lights::reposition(ns_window);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window, zoom);
}

/// Internal origins the webview may navigate to in-app: the Tauri/IPC schemes
/// and the dev/prod localhost origins. `trunk-asset` is intentionally excluded —
/// it is a fetchable image subresource, never a navigable document (a top-level
/// nav to an `.svg` would otherwise execute its embedded script outside the CSP).
fn is_internal_url(url: &tauri::Url) -> bool {
    match url.scheme() {
        "tauri" | "ipc" => true,
        "http" | "https" => matches!(
            url.host_str(),
            Some("localhost" | "tauri.localhost" | "ipc.localhost")
        ),
        _ => false,
    }
}

/// Navigation guard: any off-origin link (a rendered-markdown `<a href>`, say) is
/// cancelled in-app and handed to the OS browser via the opener. This is the
/// authoritative link boundary — even if the sanitizer ever let a dangerous href
/// through, the webview still can't be navigated away from the app.
fn navigation_guard<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    use tauri_plugin_opener::OpenerExt;
    tauri::plugin::Builder::new("navigation-guard")
        .on_navigation(|webview, url| {
            if is_internal_url(url) {
                return true;
            }
            if matches!(url.scheme(), "http" | "https" | "mailto" | "tel") {
                let _ = webview.opener().open_url(url.to_string(), None::<&str>);
            }
            false
        })
        .build()
}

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
        launch::Launch::Serve(arguments) => std::process::exit(serve::run(arguments, environment)),
        launch::Launch::Gui => run_gui(environment),
    }
}

/// Build and start the GUI application. Never returns. Exits before starting
/// when the build carries an identifier Trunk does not run under.
///
/// # Panics
///
/// Panics when the Tauri runtime cannot start.
fn run_gui(environment: Environment) {
    let context = context();
    if let Err(refusal) = app_identity::refuse_unknown(&context.config().identifier) {
        eprintln!("{refusal}");
        std::process::exit(1);
    }
    let builder = configure(
        gui_builder(),
        environment,
        WatcherState::default(),
        TrafficLights::default(),
        updates::ReleaseSource::default(),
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
fn gui_builder() -> tauri::Builder<tauri::Wry> {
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
fn gui_builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .activate_ignoring_other_apps(false)
        .plugin(drive::plugin())
}

/// Reposition the macOS traffic lights when the title bar's layout changes.
///
/// Off macOS this observes nothing: there are no traffic lights to move.
#[cfg(target_os = "macos")]
fn reposition_traffic_lights_on<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    event: &tauri::WindowEvent,
) {
    use tauri::WindowEvent;

    if matches!(
        event,
        WindowEvent::ThemeChanged(_) | WindowEvent::ScaleFactorChanged { .. }
    ) && let Ok(ns_window) = window.ns_window()
    {
        macos_traffic_lights::reposition(ns_window);
    }
}

/// Off macOS this observes nothing: there are no traffic lights to move.
#[cfg(not(target_os = "macos"))]
const fn reposition_traffic_lights_on<R: tauri::Runtime>(
    _window: &tauri::Window<R>,
    _event: &tauri::WindowEvent,
) {
}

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
/// The managed states it takes as parameters are the ones a test host
/// overrides. `Builder::manage` panics on a duplicate type, so they cannot be
/// added afterwards. `connecting` is when a try at connecting to another machine
/// has had its time, which a test host says itself.
///
/// # Panics
///
/// Panics when a managed state of the same type is already registered, or when
/// a plugin fails to initialize.
pub fn configure<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    environment: Environment,
    watcher: WatcherState,
    traffic_lights: TrafficLights,
    releases: updates::ReleaseSource,
    connecting: machines::Deadline,
) -> tauri::Builder<R> {
    configure_with_fetch_worker(
        builder,
        environment,
        watcher,
        traffic_lights,
        background_fetch::BackgroundFetch::default(),
        releases,
        connecting,
    )
}

/// Build the application with an explicit worker executable (also used by the IPC host).
///
/// # Panics
/// Panics when a managed state is already registered or a plugin fails to initialize.
pub fn configure_with_fetch_worker<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    environment: Environment,
    watcher: WatcherState,
    traffic_lights: TrafficLights,
    worker: background_fetch::BackgroundFetch,
    releases: updates::ReleaseSource,
    connecting: machines::Deadline,
) -> tauri::Builder<R> {
    let other_machines = machines::Settings::from_environment(
        |name| environment.text(name),
        std::path::Path::is_file,
    );

    backend(
        shell(builder),
        environment,
        watcher,
        traffic_lights,
        worker,
        releases,
    )
    .manage(machines::Machines::new(other_machines, connecting))
    .invoke_handler(commands::registry::handle)
}

/// What the application is to the person at its window: the plugins, the asset
/// protocol, the window-event hook and the setup that builds the menu.
fn shell<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(navigation_guard());
    // A drive instance keeps no window state: a restored frame would put its
    // window in front of the user's, and parallel instances would share one file.
    #[cfg(not(feature = "drive"))]
    let builder = builder.plugin(tauri_plugin_window_state::Builder::new().build());
    builder
        .register_asynchronous_uri_scheme_protocol("trunk-asset", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let uri = request.uri().to_string();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(serve_trunk_asset(&app, &uri));
            });
        })
        // Live resize is handled flicker-free by the NSWindowDidResize observer
        // (see macos_traffic_lights); this covers the other title-bar relayouts:
        // appearance change and monitor-to-monitor scale changes.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
                && !updates::allow_exit(window.app_handle())
            {
                api.prevent_close();
            }
            reposition_traffic_lights_on(window, event);
        })
        .setup(setup_app)
}

/// Serve a `trunk-asset://` request from the repository the URL names.
///
/// The repository is on this machine or another. The webview asks for each one on
/// the main thread, so the read runs on the blocking pool and a large image never
/// holds up the interface.
///
/// # Panics
///
/// Panics when a lock on the open repositories or on the machines is poisoned.
#[must_use]
pub fn serve_trunk_asset<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    uri: &str,
) -> tauri::http::Response<std::borrow::Cow<'static, [u8]>> {
    let read = machines::asset(app, uri).map_or_else(
        || commands::markdown::resolve_trunk_asset(app, uri).ok(),
        Result::ok,
    );

    match read {
        Some((bytes, mime)) => tauri::http::Response::builder()
            .status(tauri::http::StatusCode::OK)
            .header(tauri::http::header::CONTENT_TYPE, mime)
            // Custom-protocol responses don't inherit the app CSP: pin the
            // declared MIME (no content sniffing) and neuter any script an
            // SVG might carry, so a served asset can't execute as a document.
            .header(tauri::http::header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(
                tauri::http::header::CONTENT_SECURITY_POLICY,
                "script-src 'none'; sandbox",
            )
            .body(std::borrow::Cow::Owned(bytes))
            .expect("building a byte-body response cannot fail"),
        None => tauri::http::Response::builder()
            .status(tauri::http::StatusCode::NOT_FOUND)
            .body(std::borrow::Cow::Borrowed(&b""[..]))
            .expect("building an empty response cannot fail"),
    }
}

/// Point sharing's launch agent at this Trunk when the one it names is gone, so a
/// moved or renamed app shares again from the next login.
fn repair_sharing<R: tauri::Runtime>(app: &tauri::App<R>) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let (Ok(program), Ok(folders)) = (
        std::env::current_exe(),
        sharing::folders(&app.state::<Environment>()),
    ) else {
        return;
    };
    let places = sharing::places(&app.config().identifier, program, &folders);
    if let Err(error) = sharing::repair(&places) {
        eprintln!("sharing's launch agent could not be repaired: {error}");
    }
}

/// Read the update record, build the app menu, start the repository's services, and
/// place the traffic lights.
fn setup_app<R: tauri::Runtime>(app: &mut tauri::App<R>) -> Result<(), Box<dyn std::error::Error>> {
    updates::initialize(app.handle());
    app.set_menu(build_menu(app)?)?;

    app.on_menu_event(|app, event| {
        match event.id().as_ref() {
            "updates-open" => {
                let _ = app.emit("updates-open", ());
                return;
            }
            "settings-open" => {
                let _ = app.emit("settings-open", ());
                return;
            }
            _ => {}
        }
        let Ok(_activity) = activity::Activity::for_app(app) else {
            return;
        };
        if event.id().as_ref() == "find" {
            let _ = app.emit("search-toggle", ());
        } else if event.id().as_ref() == "review-toggle" {
            let _ = app.emit("review-toggle", ());
        } else if event.id().as_ref() == "file-history-find" {
            let _ = app.emit("file-history-find", ());
        }
    });

    start_repository_services(app);
    repair_sharing(app);

    // Re-inset on every live resize (flicker-free), and position once before
    // the first paint. The frontend reports the restored zoom on mount via
    // set_traffic_light_zoom; other relayouts go through on_window_event.
    #[cfg(target_os = "macos")]
    {
        macos_traffic_lights::observe_resize();
        if let Some(window) = app.get_webview_window("main")
            && let Ok(ns_window) = window.ns_window()
        {
            macos_traffic_lights::reposition(ns_window);
        }
    }

    Ok(())
}

/// Start what a repository needs beside its commands: the PATH lookup its git runs
/// under, the review-store poll, and the move of review threads when commits are
/// rewritten.
fn start_repository_services<R: tauri::Runtime>(app: &tauri::App<R>) {
    shell_env::resolve_in_background();
    start_review_poll(app);
    commands::review::follow_on_publication(app.handle());
}

/// The application, edit, view and window menus.
fn build_menu<R: tauri::Runtime>(
    app: &tauri::App<R>,
) -> Result<tauri::menu::Menu<R>, tauri::Error> {
    let find = MenuItemBuilder::with_id("find", "Find")
        .accelerator("CmdOrCtrl+F")
        .build(app)?;

    // View → Start/End Code Review menu item; emits `review-toggle` so the
    // frontend can flip review mode. No keyboard accelerator — user UAT
    // surfaced a clash with launcher-tool shortcuts.
    let review_item =
        MenuItemBuilder::with_id("review-toggle", "Toggle Review Panel").build(app)?;

    let file_history_item = MenuItemBuilder::with_id("file-history-find", "File History…")
        .accelerator("CmdOrCtrl+Shift+H")
        .build(app)?;

    let settings_item = MenuItemBuilder::with_id("settings-open", "Settings…")
        .accelerator("CmdOrCtrl+,")
        .build(app)?;
    let updates_item = MenuItemBuilder::with_id("updates-open", "Check for Updates…").build(app)?;
    let app_menu = SubmenuBuilder::new(app, "Trunk")
        .about(None)
        .separator()
        .item(&settings_item)
        .item(&updates_item)
        .separator()
        .quit()
        .build()?;

    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .separator()
        .item(&find)
        .build()?;

    let file_labels = file_labels::submenu(app)?;
    let view_menu = SubmenuBuilder::new(app, "View")
        .item(&file_labels)
        .item(&review_item)
        .item(&file_history_item)
        .fullscreen()
        .build()?;

    let window_menu = SubmenuBuilder::new(app, "Window").minimize().build()?;

    let menu = MenuBuilder::new(app)
        .item(&app_menu)
        .item(&edit_menu)
        .item(&view_menu)
        .item(&window_menu)
        .build()?;
    Ok(menu)
}

/// Announce foreign store commits — a CLI reply, another instance — so they
/// appear without a restart.
///
/// The payload-free emit means "refresh yours"; the app's own writes also land
/// here and cause a benign self-refetch, the same shape as the per-repo emits.
fn start_review_poll<R: tauri::Runtime>(app: &tauri::App<R>) {
    let Ok(_activity) = activity::Activity::for_app(app.handle()) else {
        return;
    };
    match crate::commands::store_data_dir(app.handle()) {
        Ok(data_dir) => {
            let handle = app.handle().clone();
            app.manage(trunk_review::reviewdb::poll::spawn(&data_dir, move || {
                let Ok(_activity) = activity::Activity::for_app(&handle) else {
                    return;
                };
                let _ = handle.emit("reviews-changed", ());
            }));
        }
        Err(e) => eprintln!("review poll not started: {e}"),
    }
}

/// The state a command can be injected with, apart from the review poll, which
/// `start_repository_services` adds once the data directory is known. One function
/// registers it for every application `configure` builds, so a command's state cannot
/// be present in one and missing in another.
fn backend<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    environment: Environment,
    watcher: WatcherState,
    traffic_lights: TrafficLights,
    worker: background_fetch::BackgroundFetch,
    releases: updates::ReleaseSource,
) -> tauri::Builder<R> {
    builder
        .manage(environment)
        .manage(RepoState(Mutex::default()))
        .manage(CommitCache::new(GraphCache::default()))
        .manage(CommitStatsCache(Mutex::default()))
        .manage(RunningOp(Mutex::default()))
        .manage(watcher)
        .manage(traffic_lights)
        .manage(ReviewStoreState(StoreSlot::default()))
        .manage(crate::state::SweptRepos::default())
        .manage(crate::state::RefVisibilityState::default())
        .manage(commands::branches::Deletions::default())
        .manage(commands::prefs::PrefsState::default())
        .manage(file_labels::FileLabels::default())
        .manage(commands::markdown::MarkdownDiffCache(Mutex::default()))
        .manage(commands::diff::CurrentSourceCache::default())
        .manage(blame::RememberedBlames::default())
        .manage(activity::ActivityState::default())
        .manage(updates::UpdateState::default())
        .manage(releases)
        .manage(worker)
}
