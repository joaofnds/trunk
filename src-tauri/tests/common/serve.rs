//! `trunk serve` as a test meets it: a harness that starts the built binary on a
//! machine of its own, and the viewer's end of the wire.

pub(crate) mod answer;
pub(crate) mod harness;
pub(crate) mod hung_login_shell;
pub(crate) mod link;
pub(crate) mod listener;
pub(crate) mod listening;
mod process;
pub(crate) mod server;
pub(crate) mod stream;
mod tailscale_stand_in;
pub(crate) mod viewer;
pub(crate) mod waiting;
pub(crate) mod web_socket;
