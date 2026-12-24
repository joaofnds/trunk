//! The native menu bar, and the event each of its items sends the window.

use tauri::menu::{MenuBuilder, MenuEvent, MenuItemBuilder, Submenu, SubmenuBuilder};
use tauri::{App, AppHandle, Emitter, Runtime};

use crate::activity::Activity;
use crate::file_labels;

/// Give the application its menu bar.
///
/// # Errors
///
/// Returns Tauri's error when a menu will not build.
pub(crate) fn install<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .item(&application(app)?)
        .item(&edit(app)?)
        .item(&view(app)?)
        .item(&SubmenuBuilder::new(app, "Window").minimize().build()?)
        .build()?;

    app.set_menu(menu)?;
    app.on_menu_event(|app, event| chosen(app, &event));

    Ok(())
}

fn application<R: Runtime>(app: &App<R>) -> tauri::Result<Submenu<R>> {
    let settings = MenuItemBuilder::with_id("settings-open", "Settings…")
        .accelerator("CmdOrCtrl+,")
        .build(app)?;
    let updates = MenuItemBuilder::with_id("updates-open", "Check for Updates…").build(app)?;

    SubmenuBuilder::new(app, "Trunk")
        .about(None)
        .separator()
        .item(&settings)
        .item(&updates)
        .separator()
        .quit()
        .build()
}

fn edit<R: Runtime>(app: &App<R>) -> tauri::Result<Submenu<R>> {
    let find = MenuItemBuilder::with_id("find", "Find")
        .accelerator("CmdOrCtrl+F")
        .build(app)?;

    SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .separator()
        .item(&find)
        .build()
}

/// The review item carries no accelerator, because the ones tried clash with the
/// shortcuts of launcher tools.
fn view<R: Runtime>(app: &App<R>) -> tauri::Result<Submenu<R>> {
    let file_labels = file_labels::submenu(app)?;
    let review = MenuItemBuilder::with_id("review-toggle", "Toggle Review Panel").build(app)?;
    let file_history = MenuItemBuilder::with_id("file-history-find", "File History…")
        .accelerator("CmdOrCtrl+Shift+H")
        .build(app)?;

    SubmenuBuilder::new(app, "View")
        .item(&file_labels)
        .item(&review)
        .item(&file_history)
        .fullscreen()
        .build()
}

/// Tell the window which item was chosen. Settings and updates open even while an
/// update holds the application still, and the rest wait for it to be over.
fn chosen<R: Runtime>(app: &AppHandle<R>, event: &MenuEvent) {
    let sent = match event.id().as_ref() {
        "updates-open" => app.emit("updates-open", ()),
        "settings-open" => app.emit("settings-open", ()),
        item => {
            let Ok(_activity) = Activity::for_app(app) else {
                return;
            };

            match item {
                "find" => app.emit("search-toggle", ()),
                "review-toggle" => app.emit("review-toggle", ()),
                "file-history-find" => app.emit("file-history-find", ()),
                _ => Ok(()),
            }
        }
    };

    if let Err(error) = sent {
        eprintln!("the menu could not reach the window: {error}");
    }
}
