use std::sync::mpsc;

use serde_json::Value;
use tauri::{App, Listener};
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};
use trunk_lib::background_fetch::BackgroundFetch;
use trunk_lib::headless::{self, Caller, Headless};
use trunk_lib::repo_changed::RepoChanged;
use trunk_lib::traffic_lights::TrafficLights;
use trunk_lib::watcher::WatcherState;

pub(crate) struct ApplicationHarness {
    environment: Environment,
    watcher: WatcherState,
    background_fetch: BackgroundFetch,
    releases: trunk_lib::ReleaseSource,
}

impl ApplicationHarness {
    #[expect(
        clippy::disallowed_methods,
        reason = "Tauri finds the preferences through the process, so the review store has to as well"
    )]
    pub(crate) fn setup() -> Self {
        Self {
            environment: Environment::of_this_process(),
            watcher: WatcherState::disabled(),
            background_fetch: BackgroundFetch::default(),
            releases: trunk_lib::ReleaseSource::new(|| async {
                Err(TrunkError::new(
                    Code::UpdateUndelivered,
                    "the test offers no releases",
                ))
            }),
        }
    }

    pub(crate) fn with_environment(mut self, environment: Environment) -> Self {
        self.environment = environment;
        self
    }

    pub(crate) fn with_watcher(mut self, watcher: WatcherState) -> Self {
        self.watcher = watcher;
        self
    }

    pub(crate) fn with_background_fetch(mut self, background_fetch: BackgroundFetch) -> Self {
        self.background_fetch = background_fetch;
        self
    }

    pub(crate) fn with_releases(mut self, releases: trunk_lib::ReleaseSource) -> Self {
        self.releases = releases;
        self
    }

    pub(crate) fn boot(self) -> Headless {
        let builder = trunk_lib::configure(
            headless::builder(),
            trunk_lib::Backend {
                environment: self.environment,
                watcher: self.watcher,
                traffic_lights: TrafficLights::disabled(),
                background_fetch: self.background_fetch,
                releases: self.releases,
            },
            trunk_lib::machines::Deadline::told_by(drop),
        );

        Headless::boot(builder).expect("build the application on the mock runtime")
    }
}

pub(crate) fn invoke(caller: &Caller, command: &str, args: Value) -> Result<Value, Value> {
    super::calls::in_json(super::calls::answer(caller, command, args))
}

pub(crate) fn announced_changes(app: &App<headless::Runtime>) -> mpsc::Receiver<RepoChanged> {
    let (heard, changes) = mpsc::channel();
    app.listen_any("repo-changed", move |event| {
        let _ = heard.send(serde_json::from_str(event.payload()).unwrap());
    });

    changes
}
