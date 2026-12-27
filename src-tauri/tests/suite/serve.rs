//! Every server runs under a home directory and a store of its own, since the test-built
//! binary carries the shipped identifier and refuses to start where nothing names it a
//! store.
#![cfg(unix)]

mod assets;
mod ending;
mod fixtures;
mod listener_admission;
mod listener_capacity;
mod listener_sessions;
mod listener_updates;
mod requests;
mod shared_reviews;
