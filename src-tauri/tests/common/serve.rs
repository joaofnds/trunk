//! `trunk serve` as a test meets it: a harness that starts the built binary on a
//! machine of its own, and the viewer's end of the wire.

pub mod answer;
pub mod harness;
pub mod hung_login_shell;
pub mod link;
pub mod listener;
pub mod listening;
mod process;
pub mod server;
pub mod stream;
mod tailscale_stand_in;
pub mod viewer;
pub mod waiting;
pub mod web_socket;
