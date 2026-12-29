mod sharing_open_login_items;
mod sharing_state;
mod sharing_turn_off;
mod sharing_turn_on;

use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};
use tokio::time::Sleep;
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;

use crate::sharing::agent::TIME_TO_STOP;
use crate::sharing::{self, Host, Mac, Wait, Waits};

pub(crate) use sharing_open_login_items::*;
pub(crate) use sharing_state::*;
pub(crate) use sharing_turn_off::*;
pub(crate) use sharing_turn_on::*;

/// A listener launchd started binds its port in milliseconds, once dscl has listed the
/// accounts.
const TIME_TO_LISTEN: Duration = Duration::from_secs(10);

const LOOK_AGAIN: Duration = Duration::from_millis(100);

fn host<R: Runtime>(app: &AppHandle<R>) -> Result<Host, TrunkError> {
    sharing::host(
        &sharing::Build {
            identifier: &app.config().identifier,
            macos: cfg!(target_os = "macos"),
        },
        || sharing::folders(&app.state::<Environment>()),
        std::env::current_exe,
    )
}

#[expect(
    clippy::disallowed_methods,
    reason = "the waits it hands on are the real ones"
)]
fn waits() -> Waits<impl Fn() -> Sleep, impl Fn(Wait) -> Sleep> {
    Waits {
        look_again: || tokio::time::sleep(LOOK_AGAIN),
        deadline: |wait| {
            tokio::time::sleep(match wait {
                Wait::Stopping => TIME_TO_STOP,
                Wait::Listening => TIME_TO_LISTEN,
            })
        },
    }
}

fn mac<R: Runtime>(app: &AppHandle<R>) -> Mac {
    let environment = app.state::<Environment>();

    Mac::from_environment(|name| environment.text(name))
}
