mod carrier;
mod dial;
mod failure;
#[cfg(feature = "test-util")]
mod program;
#[cfg(feature = "test-util")]
mod stand_in;

use crate::tailscale::Tailscale;
use carrier::carried;
use dial::dial;
#[cfg(feature = "test-util")]
use program::run;
#[cfg(feature = "test-util")]
use stand_in::StandIn;

pub(super) use carrier::Carrier;
pub(super) use failure::Failure;
pub use failure::Unreached;

#[derive(Clone)]
pub struct Settings(Route);

#[derive(Clone)]
enum Route {
    Tailnet {
        tailscale: Tailscale,
        #[cfg(feature = "test-util")]
        stand_in: StandIn,
    },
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
    pub(crate) fn from_environment(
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

    pub(super) fn tailscale(settings: Option<&Self>) -> Option<&Tailscale> {
        match &settings?.0 {
            Route::Tailnet { tailscale, .. } => Some(tailscale),
            #[cfg(feature = "test-util")]
            Route::Program(_) => None,
        }
    }

    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn program(program: impl Into<std::path::PathBuf>) -> Self {
        Self(Route::Program(program.into()))
    }

    /// The stream to the Trunk on `machine`. `failed` is told why it was not reached
    /// before the stream's output ends, which it then does with no byte read.
    pub(super) fn reach(
        &self,
        machine: &str,
        failed: impl FnOnce(Failure) + Send + 'static,
    ) -> Carrier {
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

                let dialed = async move {
                    dial(
                        &tailscale,
                        #[cfg(feature = "test-util")]
                        &stand_in,
                        &machine,
                    )
                    .await
                };
                carried(dialed, failed)
            }
            #[cfg(feature = "test-util")]
            Route::Program(program) => run(program, machine),
        }
    }
}

#[cfg(test)]
mod tests;
