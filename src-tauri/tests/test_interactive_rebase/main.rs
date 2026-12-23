//! Replaying a range of commits from an edited list: the list Trunk offers, the messages it carries and the starts it refuses.

mod base_of_the_list;
#[path = "../common/mod.rs"]
mod common;
mod fixtures;
mod fork_point;
mod from_the_base;
mod merges_in_the_range;
mod messages;
mod refused_starts;
mod todo_file;
mod todo_list;
mod when_another_writer_runs_meanwhile;
