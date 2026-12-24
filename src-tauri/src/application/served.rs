use trunk_git::environment::Environment;

use super::{Backend, start_repository_services};
use crate::background_fetch::BackgroundFetch;
use crate::commands;
use crate::headless::{self, Headless};
use crate::serve::Application;
use crate::traffic_lights::TrafficLights;
use crate::updates::ReleaseSource;
use crate::watcher::WatcherState;

/// What `trunk serve` answers a viewer with: Trunk's repository commands and the requests
/// about this machine, with the services a repository needs beside them.
#[must_use]
pub fn served(environment: Environment) -> Application {
    Application::new(commands::registry::SERVED, move || {
        let backend = Backend {
            environment,
            watcher: WatcherState::default(),
            traffic_lights: TrafficLights::disabled(),
            background_fetch: BackgroundFetch::default(),
            releases: ReleaseSource::default(),
        };

        Headless::boot(
            backend
                .manage_on(headless::builder())
                .invoke_handler(commands::registry::served),
        )
    })
    .starting(|headless| start_repository_services(headless.app()))
}
