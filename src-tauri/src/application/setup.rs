//! What the application does once it is built and before its window is drawn.

use tauri::{Emitter, Manager};
use trunk_git::environment::Environment;

use crate::{activity, commands, data_folder, menu, sharing, shell_env, traffic_lights, updates};

/// Read the update record, build the app menu, start the repository's services, and
/// place the traffic lights.
pub fn set_up<R: tauri::Runtime>(
    app: &mut tauri::App<R>,
) -> Result<(), Box<dyn std::error::Error>> {
    updates::initialize(app.handle());
    menu::install(app)?;
    start_repository_services(app);
    repair_sharing(app);
    traffic_lights::place(app);

    Ok(())
}

/// Start what a repository needs beside its commands: the PATH lookup its git runs
/// under, the review-store poll, and the move of review threads when commits are
/// rewritten.
pub fn start_repository_services<R: tauri::Runtime>(app: &tauri::App<R>) {
    shell_env::resolve_in_background();
    start_review_poll(app);
    commands::review::follow_on_publication(app.handle());
}

/// Announce foreign store commits, such as a CLI reply or another instance's, so they
/// appear without a restart.
///
/// The payload-free emit means "refresh yours". The app's own writes also land
/// here and cause a benign self-refetch, the same shape as the per-repo emits.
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
                let _ = handle.emit("reviews-changed", ());
            }));
        }
        Err(e) => eprintln!("review poll not started: {e}"),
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
