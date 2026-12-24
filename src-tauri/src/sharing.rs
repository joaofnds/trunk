//! Sharing, the setting that lets the user's other machines open this Mac's
//! repositories.
//!
//! Turned on, a listener answers them over the tailnet with no Trunk window open
//! here (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

pub(crate) mod agent;
mod folders;
mod host;
mod login_items;
mod look;
mod mac;
mod one_at_a_time;
mod remove_if_there;
mod repair;
mod state;
mod system;
mod turn_off;
mod turn_on;
mod waits;

#[cfg(test)]
mod fixture;

pub(crate) use folders::folders;
pub(crate) use host::{Host, host, places};
pub(crate) use login_items::open_login_items;
pub(crate) use mac::Mac;
pub(crate) use one_at_a_time::one_at_a_time;
pub(crate) use repair::repair;
pub(crate) use state::State;
pub(crate) use state::read;
pub(crate) use turn_off::TurnedOff;
pub(crate) use turn_off::turn_off;
pub(crate) use turn_on::turn_on;
pub(crate) use waits::{Wait, Waits};
