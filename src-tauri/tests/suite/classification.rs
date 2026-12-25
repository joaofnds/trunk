//! Every command belongs to the repository or to the app, stated where it is registered,
//! so that a server beside a repository can be held to the repository's commands
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).
//!
//! The scans read tokens, because a syntax visitor does not enter a macro's body.

mod command_scan;
mod command_sets;
mod fixtures;
mod handlers;
