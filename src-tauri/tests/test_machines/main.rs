//! What the viewing side sends a machine across the life and death of its connections.
//! Each connection here is a script that plays a server, run in place of reaching the
//! machine. One writes down each line it reads
//! and answers every command with nothing, except the one that makes it hang up and
//! the one for a commit message, and every request for an asset with three bytes. The
//! other keeps its answer until it has heard a beat, and a third answers with bytes
//! nothing asked for. The grace of a try at connecting runs out, and the time it
//! may take passes, when a test says so, and never by the clock.
#![cfg(unix)]

mod answers;
mod assets;
mod connecting_again;
#[path = "../common/deadlines.rs"]
mod deadlines;
#[path = "../common/fifo.rs"]
mod fifo;
mod fixtures;
mod lost_connections;
mod new_connections;
#[path = "../common/program.rs"]
mod program;
mod questions;
mod tries_that_wait;
mod unreachable_machines;
