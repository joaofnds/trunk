//! Pushing, pulling, fetching and deleting on a remote, against a real bare repository.

mod cancelled_pull;
mod classifying_errors;
mod clean_pull;
#[path = "../common/mod.rs"]
mod common;
mod deleting_a_remote_branch;
mod fixtures;
mod force_push;
mod hooks;
mod one_operation_at_a_time;
mod publishing;
mod pull_conflicts;
mod pull_safety_copy;
mod pull_strategies;
mod push_branch;
mod push_target;
mod tags;
mod when_another_writer_runs_meanwhile;
