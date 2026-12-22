//! How this Trunk reaches the Trunk on another machine: a WebSocket to Tailscale Serve
//! there, which forwards it to `trunk serve --port` (`docs/architecture/serve-wire.md`,
//! under Listening and The viewing side).

mod carrier;
mod dial;
mod failure;
#[cfg(feature = "test-util")]
mod program;
#[cfg(feature = "test-util")]
mod stand_in;

use std::io;

use crate::tailscale::Tailscale;
use carrier::carried;
use dial::dial;
#[cfg(feature = "test-util")]
use program::run;
#[cfg(feature = "test-util")]
use stand_in::StandIn;

pub use carrier::Carrier;
#[cfg(test)]
pub(super) use failure::needing_a_change;
pub(super) use failure::needing_a_change_as;
pub use failure::{Unreached, needs_a_change, unreached};

/// What reaches another machine.
#[derive(Clone)]
pub struct Settings(Route);

#[derive(Clone)]
enum Route {
    /// Through Tailscale, as the client on this machine says it stands on its
    /// tailnet.
    Tailnet {
        tailscale: Tailscale,
        #[cfg(feature = "test-util")]
        stand_in: StandIn,
    },
    /// Over the input and output of a program started for each connection, with the
    /// machine's name as its argument.
    #[cfg(feature = "test-util")]
    Program(std::path::PathBuf),
}

impl Settings {
    /// What reaches another machine through the Tailscale client on this machine,
    /// found as `Tailscale::from_environment` finds it with `variable` and
    /// `installed`. `None` when there is none, and a Trunk without one reaches no
    /// machine. A Trunk built for a test reaches every machine where
    /// `TRUNK_TAILNET_AT` says, when it says, and trusts the root in the file
    /// `TRUNK_TAILNET_ROOT` names.
    pub fn from_environment(
        variable: impl Fn(&str) -> Option<String>,
        installed: impl Fn(&std::path::Path) -> bool,
    ) -> Option<Self> {
        let tailscale = Tailscale::from_environment(&variable, installed)?;

        Some(Self(Route::Tailnet {
            tailscale,
            #[cfg(feature = "test-util")]
            stand_in: StandIn::from_environment(variable),
        }))
    }

    /// The Tailscale client this reaches machines through, `None` when it reaches
    /// them some other way.
    #[must_use]
    pub const fn tailscale(&self) -> Option<&Tailscale> {
        match &self.0 {
            Route::Tailnet { tailscale, .. } => Some(tailscale),
            #[cfg(feature = "test-util")]
            Route::Program(_) => None,
        }
    }

    /// What reaches every machine by starting `program` with the machine's name, and
    /// reading and writing the stream over its output and input.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn program(program: impl Into<std::path::PathBuf>) -> Self {
        Self(Route::Program(program.into()))
    }

    /// The stream to the Trunk on `machine`. A failure to reach it arrives as the
    /// error its output is read with, before any byte.
    ///
    /// # Errors
    ///
    /// Returns why when nothing could be started to reach it.
    pub fn reach(&self, machine: &str) -> io::Result<Carrier> {
        match &self.0 {
            Route::Tailnet {
                tailscale,
                #[cfg(feature = "test-util")]
                stand_in,
            } => {
                let tailscale = tailscale.clone();
                #[cfg(feature = "test-util")]
                let stand_in = stand_in.clone();
                let machine = machine.to_owned();

                Ok(carried(async move {
                    dial(
                        &tailscale,
                        #[cfg(feature = "test-util")]
                        &stand_in,
                        &machine,
                    )
                    .await
                }))
            }
            #[cfg(feature = "test-util")]
            Route::Program(program) => run(program, machine),
        }
    }
}

#[cfg(test)]
mod tests;
