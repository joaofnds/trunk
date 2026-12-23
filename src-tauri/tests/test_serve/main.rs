//! `trunk serve`, the built binary, driven over its standard input and output as the
//! window on another machine will drive it. Every server runs under a home directory
//! and a store of its own: the test-built binary carries the shipped identifier, and
//! without them it would read the developer's real store.
#![cfg(unix)]

mod assets;
#[path = "../common/mod.rs"]
mod common;
mod ending;
mod fixtures;
mod listener_admission;
mod listener_capacity;
mod listener_sessions;
mod listener_updates;
mod requests;
mod shared_reviews;
