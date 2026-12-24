//! The drive route's reach into `AppKit`: the window's pixels, its mouse, keys and
//! clipboard, the alert a modal loop is showing, and the app's menu bar.
//!
//! Every request here runs through the main operation queue, which `AppKit` keeps
//! draining inside a modal loop. Tauri's own main-thread dispatch goes through
//! the event loop, which a modal loop stops, so it could not reach an alert.

mod clipboard;
mod dialog;
mod focus;
mod key;
mod main_thread;
mod menu_bar;
mod mouse;
mod page;
mod undo_step;
mod wheel;
mod window;

pub(super) use clipboard::clipboard;
pub(crate) use clipboard::{release_clipboard, set_clipboard};
pub(crate) use dialog::alert;
pub(super) use dialog::press;
pub(crate) use key::{insert_text, press_key};
pub(crate) use main_thread::{MAIN_DEADLINE, WebViewAddress};
pub(crate) use menu_bar::choose_menu_bar;
pub(crate) use mouse::{MouseStep, mouse};
pub(crate) use page::keep_drawing_when_covered;
pub(super) use page::{drawing, snapshot};
pub(super) use wheel::Turn;
pub(crate) use wheel::turn_wheel;
pub(crate) use window::is_active;
pub(super) use window::{resize, set_active};

/// Parts the instance from the desktop it runs on: the user keeps their focus,
/// their mouse and their clipboard, and the app has its own of each. It replaces
/// methods `AppKit` calls, so it runs before the app starts.
pub(crate) fn stand_apart() {
    focus::never_activate();
    window::stand_as_active();
    mouse::hold_own_buttons();
    clipboard::keep_own_clipboard();
}
