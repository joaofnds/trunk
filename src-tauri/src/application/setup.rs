use tauri::Manager;
use trunk_git::environment::Environment;

use crate::state::REVIEWS_CHANGED;
use crate::{activity, commands, data_folder, menu, sharing, shell_env, traffic_lights, updates};

pub(crate) fn set_up<R: tauri::Runtime>(
    app: &mut tauri::App<R>,
) -> Result<(), Box<dyn std::error::Error>> {
    updates::initialize(app.handle());
    menu::install(app)?;
    start_repository_services(app);
    repair_sharing(app);
    traffic_lights::place(app);

    Ok(())
}

pub(crate) fn start_repository_services<R: tauri::Runtime>(app: &tauri::App<R>) {
    shell_env::resolve_in_background();
    start_review_services(app);
}

/// A host on the mock runtime calls this itself, since that runtime never runs the
/// application's setup.
///
/// # Panics
///
/// Panics when the commit cache's observer lock is poisoned.
pub fn start_review_services<R: tauri::Runtime>(app: &tauri::App<R>) {
    start_review_poll(app);
    commands::review::follow_on_publication(app.handle());
}

/// The app's own writes also land here and cause a benign refetch.
fn start_review_poll<R: tauri::Runtime>(app: &tauri::App<R>) {
    let Ok(_activity) = activity::Activity::for_app(app.handle()) else {
        return;
    };
    match data_folder::of_reviews(app.handle()) {
        Ok(data_dir) => {
            let handle = app.handle().clone();
            app.manage(trunk_review::reviewdb::poll::spawn(&data_dir, move || {
                let Ok(_activity) = activity::Activity::for_app(&handle) else {
                    return;
                };
                let _ = REVIEWS_CHANGED.emit(&handle, &None);
            }));
        }
        Err(e) => eprintln!("review poll not started: {e}"),
    }
}

/// A moved or renamed app shares again from the next login.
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
