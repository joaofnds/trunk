//! The persistent review store, on a real repository.

mod access;
mod commits;
#[path = "../common/mod.rs"]
mod common;
mod current_file;
mod deleting;
mod derived_state;
mod document;
mod drafts;
mod editing;
mod events;
mod excerpts;
mod fixtures;
mod last_action;
mod migrations;
mod pins;
mod replies;
mod reviews;
mod revision;
mod snapshots;
mod staleness;
mod threads;
mod transitions;
