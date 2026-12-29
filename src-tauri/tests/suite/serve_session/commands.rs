use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use tauri::{AppHandle, Emitter, Runtime, State};
use trunk_lib::headless;
use trunk_lib::headless::Headless;
use trunk_lib::serve::Application;

use super::COMMANDS;

pub(super) struct Hold(pub(super) Mutex<Receiver<()>>);

#[tauri::command]
pub(super) async fn held(hold: State<'_, Hold>) -> Result<(), ()> {
    hold.0.lock().unwrap().recv().map_err(|_| ())
}

#[tauri::command]
pub(super) async fn panics() {
    panic!("a command that panics");
}

pub(super) fn four_commands(release: Receiver<()>) -> Application {
    Application::new(COMMANDS, move || {
        Headless::boot(
            headless::builder()
                .manage(Hold(Mutex::new(release)))
                .invoke_handler(tauri::generate_handler![echoes, held, panics, announces]),
        )
    })
}

#[tauri::command]
async fn echoes(text: String) -> String {
    text
}

#[expect(
    clippy::disallowed_methods,
    reason = "the session reads an event's name and passes on whatever it carries"
)]
#[tauri::command]
async fn announces<R: Runtime>(app: AppHandle<R>) {
    for name in [
        "repo-changed",
        "updates-changed",
        "reviews-changed",
        "settings-open",
        "watch-unavailable",
    ] {
        app.emit(name, format!("about {name}")).unwrap();
    }
}
