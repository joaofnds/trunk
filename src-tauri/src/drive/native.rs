//! The drive route's reach into `AppKit`: the window's pixels, the alert a
//! modal loop is showing, the app's menu bar, and key presses.
//!
//! Every request here runs through the main operation queue, which `AppKit` keeps
//! draining inside a modal loop. Tauri's own main-thread dispatch goes through
//! the event loop, which a modal loop stops, so it could not reach an alert.

mod chord;
mod dialog;
mod focus;
mod main_thread;
mod menu_bar;
mod page;

pub use chord::chord;
pub use dialog::{alert, press};
pub use focus::never_activate;
pub use main_thread::WebViewAddress;
pub use menu_bar::choose_menu_bar;
pub use page::{drawing, keep_drawing_when_covered, snapshot};
