pub mod activity;
mod app_identity;
pub mod background_fetch;
pub mod cli;
pub mod commands;
#[cfg(feature = "drive")]
mod drive;
#[cfg(all(feature = "drive", not(target_os = "macos")))]
compile_error!("the drive route reaches into AppKit and builds on macOS only");
#[cfg(any(feature = "drive", all(test, unix)))]
mod drive_socket;
pub mod events;
pub mod fetch_worker;
mod file_labels;
pub mod launch;
#[cfg(target_os = "macos")]
mod macos_traffic_lights;
#[cfg(target_os = "macos")]
mod macos_webview;
pub use trunk_git::ref_state;
pub mod remote_ops;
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

/// Run an isolated fetch worker, the `trunk` CLI, or the desktop application.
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
    let args: Vec<String> = std::env::args().collect();

    match launch::Launch::of(&args) {
        launch::Launch::Cli(cli_args) => std::process::exit(cli::run(cli_args)),
        launch::Launch::Gui => run_gui(),
    }
}

/// Build and start the GUI application. Never returns. Exits before starting
/// when the build carries an identifier Trunk does not run under.
///
/// # Panics
///
/// Panics when the Tauri runtime cannot start.
fn run_gui() {
    let context = context();
    if let Err(refusal) = app_identity::refuse_unknown(&context.config().identifier) {
        eprintln!("{refusal}");
        std::process::exit(1);
    }
    let builder = configure(
        gui_builder(),
        WatcherState::default(),
        TrafficLights::default(),
        updates::ReleaseSource::default(),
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
/// added afterwards.
///
/// # Panics
///
/// Panics when a managed state of the same type is already registered, or when
/// a plugin fails to initialize.
pub fn configure<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    watcher: WatcherState,
    traffic_lights: TrafficLights,
    releases: updates::ReleaseSource,
) -> tauri::Builder<R> {
    configure_with_fetch_worker(
        builder,
        watcher,
        traffic_lights,
        background_fetch::BackgroundFetch::default(),
        releases,
    )
}

/// Build the application with an explicit worker executable (also used by the IPC host).
///
/// # Panics
/// Panics when a managed state is already registered or a plugin fails to initialize.
pub fn configure_with_fetch_worker<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    watcher: WatcherState,
    traffic_lights: TrafficLights,
    worker: background_fetch::BackgroundFetch,
    releases: updates::ReleaseSource,
) -> tauri::Builder<R> {
    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(navigation_guard());
    // A drive instance keeps no window state: a restored frame would put its
    // window in front of the user's, and parallel instances would share one file.
    #[cfg(not(feature = "drive"))]
    let builder = builder.plugin(tauri_plugin_window_state::Builder::new().build());
    let builder = builder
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
        .setup(setup_app);

    let builder = register_state(builder, watcher, traffic_lights)
        .manage(activity::ActivityState::default())
        .manage(updates::UpdateState::default())
        .manage(releases)
        .manage(worker);
    let commands: fn(tauri::ipc::Invoke<R>) -> bool = tauri::generate_handler![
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
        commands::prefs::prefs_get,
        commands::prefs::prefs_set,
        commands::prefs::prefs_open_tabs,
        commands::repo::enclosing_repository,
        commands::repo::open_repo,
        commands::repo::close_repo,
        commands::repo::force_close_repo,
        commands::markdown::read_file_at,
        commands::markdown::render_markdown_diff,
        commands::markdown::render_comment_preview,
        commands::history::get_commit_graph,
        commands::history::refresh_commit_graph,
        commands::history::set_ref_visibility,
        commands::history::get_commit_stats,
        commands::history::commit_stat,
        commands::history::get_wip_diff_stats,
        commands::history::search_commits,
        commands::path_history::path_history,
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
        commands::merge_editor::highlight_merge_output,
        commands::merge_editor::save_merge_result,
        commands::merge_editor::mark::prepare_mark_resolved,
        commands::merge_editor::mark::mark_conflicts_resolved,
        commands::interactive_rebase::get_rebase_todo,
        commands::interactive_rebase::start_interactive_rebase,
    ];
    builder.invoke_handler(move |invoke| {
        if invoke.message.command() == "prefs_set_tabs" {
            return commands::prefs::prefs_set_tabs(invoke);
        }
        commands(invoke)
    })
}

/// Serve a `trunk-asset://` request from the repository the URL names. The
/// webview asks for each one on the main thread, so the read runs on the
/// blocking pool and a large image never holds up the interface.
fn serve_trunk_asset<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    uri: &str,
) -> tauri::http::Response<std::borrow::Cow<'static, [u8]>> {
    match commands::markdown::resolve_trunk_asset(app, uri) {
        Ok((bytes, mime)) => tauri::http::Response::builder()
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
        Err(_) => tauri::http::Response::builder()
            .status(tauri::http::StatusCode::NOT_FOUND)
            .body(std::borrow::Cow::Borrowed(&b""[..]))
            .expect("building an empty response cannot fail"),
    }
}

/// Start the PATH lookup, build the app menu, start the review-store poll, and
/// place the traffic lights.
fn setup_app<R: tauri::Runtime>(app: &mut tauri::App<R>) -> Result<(), Box<dyn std::error::Error>> {
    shell_env::resolve_in_background();
    updates::initialize(app.handle());
    app.set_menu(build_menu(app)?)?;

    app.on_menu_event(|app, event| {
        if event.id().as_ref() == "updates-open" {
            let _ = app.emit("updates-open", ());
            return;
        }
        let Ok(_activity) = activity::Activity::for_app(app) else {
            return;
        };
        if event.id().as_ref() == "find" {
            let _ = app.emit("search-toggle", ());
        } else if event.id().as_ref() == "review-toggle" {
            let _ = app.emit("review-toggle", ());
        }
    });

    start_review_poll(app);
    commands::review::follow_on_publication(app.handle());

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

/// The application, edit, view and window menus.
fn build_menu<R: tauri::Runtime>(
    app: &tauri::App<R>,
) -> Result<tauri::menu::Menu<R>, tauri::Error> {
    let find = MenuItemBuilder::with_id("find", "Find")
        .accelerator("CmdOrCtrl+F")
        .build(app)?;

    // View → Start/End Code Review menu item; emits `review-toggle` so the
    // frontend can flip review mode. No keyboard accelerator — user UAT
    // surfaced a clash with launcher-tool shortcuts (Phase 72 gap closure).
    let review_item =
        MenuItemBuilder::with_id("review-toggle", "Toggle Review Panel").build(app)?;

    let updates_item = MenuItemBuilder::with_id("updates-open", "Check for Updates…").build(app)?;
    let app_menu = SubmenuBuilder::new(app, "Trunk")
        .about(None)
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

/// Register every piece of state a command can be injected with.
fn register_state<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    watcher: WatcherState,
    traffic_lights: TrafficLights,
) -> tauri::Builder<R> {
    builder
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
}
