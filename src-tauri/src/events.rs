//! The names of the events the backend emits, by which machine they are about.
//!
//! A Trunk that serves a repository to a window on another machine may send that
//! window the repository events and nothing else, so an event that belongs to the app
//! cannot arrive from a server
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).
//! `tests/test_classification.rs` fails on an emitted name that is not in exactly one
//! of the two sets.

/// Events about a repository: its history, its working tree and its reviews.
pub const REPOSITORY: &[&str] = &["repo-changed", "reviews-changed", "watch-unavailable"];

/// Events about the application and its window: updates, the menu, the file-label
/// style and its connections to other machines.
pub const APP: &[&str] = &[
    "updates-changed",
    "updates-open",
    "settings-open",
    "search-toggle",
    "review-toggle",
    "file-history-find",
    "file-label-style-changed",
    "file-label-style-save-failed",
    "machine-connection-changed",
];
