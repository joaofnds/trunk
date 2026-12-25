//! The application answering its commands over real IPC, on a mock runtime.

#[cfg(unix)]
mod changing_a_repository;
#[cfg(unix)]
mod closing_while_running;
mod comparing_two_branches;
mod continuing_an_operation;
mod fixtures;
mod graph_reads;
mod handlers;
mod installations;
mod repositories_not_open;
mod update_preparation;
