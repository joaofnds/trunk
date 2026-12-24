//! Trunk's code review domain: the review store, the review document, and resolving a
//! comment against the repository it was made on. It depends on neither Tauri nor the
//! app's syntax highlighting.

pub mod anchor;
pub mod channel;
pub mod commit_set;
pub mod content_pin;
pub mod contents;
pub mod delivery;
pub mod doc;
pub mod follow;
pub mod guide;
pub mod range;
pub mod resolution;
pub mod reviewdb;
pub mod snapshot;
pub mod snapshot_pins;
pub mod submission;
pub mod target;
#[cfg(test)]
mod test_history;
pub mod thread_state;
pub mod working_files;
