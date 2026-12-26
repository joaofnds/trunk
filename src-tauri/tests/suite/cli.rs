//! The `trunk review` commands, driven through the built app binary as a user's agent
//! runs them. Every run sets `TRUNK_DATA_DIR` to a scratch directory, since the binary
//! carries the released app's identifier and would otherwise open the real store.

mod address;
mod app_binary;
mod archived_reviews;
mod fixtures;
mod forged_text;
mod held_comments;
mod help;
mod list;
mod reply;
mod reviews_left_in_the_window;
mod show;
mod thread;
mod thread_json;
mod threads;
mod watch;
mod watch_in_process;
mod watch_locations;
mod watch_removals;
mod watch_rewrites;
mod watch_stale;
mod whole_file_threads;
