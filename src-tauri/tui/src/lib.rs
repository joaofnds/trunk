pub mod app;
pub mod clock;
pub mod detail;
pub mod diff;
pub mod editor;
pub mod event_loop;
#[cfg(test)]
mod fake_editor;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod journeys;
#[cfg(test)]
mod keyboard;
pub mod keymap;
pub mod labels;
pub mod loader;
pub mod patch;
pub mod rails;
pub mod rows;
pub mod search;
pub mod sidebar;
pub mod staging;
pub mod terminal;
pub mod terminal_editor;
pub mod theme;
pub mod ui;
pub mod watch;
