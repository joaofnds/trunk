#![forbid(unsafe_code)]

pub mod app;
pub mod clock;
mod detail;
mod diff;
mod editor;
pub mod event_loop;
#[cfg(test)]
mod fake_editor;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod gui_cases;
#[cfg(test)]
mod gui_colors;
#[cfg(test)]
mod journeys;
#[cfg(test)]
mod keyboard;
mod keymap;
mod labels;
pub mod loader;
pub mod rails;
mod rows;
mod shown_path;
mod staging;
pub mod terminal;
pub mod terminal_editor;
mod theme;
pub mod ui;
pub mod watch;
