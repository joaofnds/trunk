//! The commands that read and store the user's preferences.

mod prefs_get;
mod prefs_open_tabs;
mod prefs_set;
mod prefs_set_tabs;

use super::resolve_data_dir;

pub use prefs_get::*;
pub use prefs_open_tabs::*;
pub use prefs_set::*;
pub(crate) use prefs_set_tabs::prefs_set_tabs;
