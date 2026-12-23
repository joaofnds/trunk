//! Every command and every backend event belongs to the repository or to the app,
//! stated where it is registered or named, so that a server beside a repository can be
//! held to the repository's commands and events
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).
//!
//! The scans read tokens, because a syntax visitor does not enter a macro's body.

#[path = "../common/calls.rs"]
mod calls;
mod command_scan;
mod command_sets;
#[path = "../common/commands.rs"]
mod commands;
mod event_scan;
mod event_sets;
mod fixtures;
mod handlers;
