use tauri::test::{MockRuntime, mock_builder};
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

use super::Backend;
use crate::background_fetch::BackgroundFetch;
use crate::traffic_lights::TrafficLights;
use crate::updates::ReleaseSource;
use crate::watcher::WatcherState;

pub(crate) fn backend() -> Backend {
    Backend {
        environment: Environment::default(),
        watcher: WatcherState::disabled(),
        traffic_lights: TrafficLights::disabled(),
        background_fetch: BackgroundFetch::default(),
        releases: ReleaseSource::new(|| async {
            Err(TrunkError::new(
                Code::UpdateUndelivered,
                "the test offers no releases",
            ))
        }),
    }
}

pub(crate) fn builder(backend: Backend) -> tauri::Builder<MockRuntime> {
    backend.manage_on(mock_builder())
}
