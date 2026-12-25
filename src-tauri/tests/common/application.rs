//! The whole application on the mock runtime, as an integration test meets it: built
//! as `run()` builds it, minus the runtime and the two plugins `configure` leaves to
//! `run()`, and called through its `main` webview with the real capability set.

use std::path::PathBuf;
use std::sync::mpsc;

use serde_json::Value;
use tauri::{App, Listener};
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};
use trunk_lib::background_fetch::BackgroundFetch;
use trunk_lib::headless::{self, Caller, Headless};
use trunk_lib::traffic_lights::TrafficLights;
use trunk_lib::watcher::{RepoChanged, WatcherState};

/// What a test chooses about the application it boots. Everything else is as `run()`
/// builds it.
pub(crate) struct ApplicationHarness {
    environment: Environment,
    watcher: WatcherState,
    releases: trunk_lib::ReleaseSource,
    fetch_worker: PathBuf,
}

impl ApplicationHarness {
    /// An application that watches no repository, fetches with `trunk`, the built
    /// binary, which only a test crate can name (`env!("CARGO_BIN_EXE_trunk")`), and
    /// finds no release when it checks for one. A test that checks names the releases it
    /// is offered, so no test asks the network.
    #[expect(
        clippy::disallowed_methods,
        reason = "Tauri finds the preferences through the process, so the review store has to as well"
    )]
    pub(crate) fn setup(trunk: &str) -> Self {
        Self {
            environment: Environment::of_this_process(),
            watcher: WatcherState::disabled(),
            releases: trunk_lib::ReleaseSource::new(|| async {
                Err(TrunkError::new(
                    Code::UpdateUndelivered,
                    "the test offers no releases",
                ))
            }),
            fetch_worker: PathBuf::from(trunk),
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

    pub(crate) fn with_releases(mut self, releases: trunk_lib::ReleaseSource) -> Self {
        self.releases = releases;
        self
    }

    pub(crate) fn with_fetch_worker(mut self, fetch_worker: PathBuf) -> Self {
        self.fetch_worker = fetch_worker;
        self
    }

    pub(crate) fn boot(self) -> Headless {
        let builder = trunk_lib::configure(
            headless::builder(),
            trunk_lib::Backend {
                environment: self.environment,
                watcher: self.watcher,
                traffic_lights: TrafficLights::disabled(),
                background_fetch: BackgroundFetch::new(self.fetch_worker),
                releases: self.releases,
            },
            trunk_lib::machines::Deadline::told_by(drop),
        );

        Headless::boot(builder).expect("build the application on the mock runtime")
    }
}

/// Call `command` with `args` as the webview would, and wait for the value it answers
/// or the error it rejects with.
pub(crate) fn invoke(caller: &Caller, command: &str, args: Value) -> Result<Value, Value> {
    super::calls::in_json(super::calls::answer(caller, command, args))
}

/// The changes to a repository `app` announces from here on, in the order it does.
pub(crate) fn announced_changes(app: &App<headless::Runtime>) -> mpsc::Receiver<RepoChanged> {
    let (heard, changes) = mpsc::channel();
    app.listen_any("repo-changed", move |event| {
        let _ = heard.send(serde_json::from_str(event.payload()).unwrap());
    });

    changes
}
