//! Pushing, pulling, fetching and deleting on a remote, against a real bare repository.

mod cancelled_pull;
#[cfg(unix)]
mod cancelled_too_late;
mod classifying_errors;
mod clean_pull;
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
mod telling_of_a_failure;
mod when_another_writer_runs_meanwhile;
