use std::sync::Arc;

use semver::Version;
use serde_json::json;
use tauri::test::{MockRuntime, mock_context, noop_assets};
use tauri::{App, Context, Manager};
use tauri_plugin_updater::Update;
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};
use trunk_update_release::{Package, Release, Target};

use super::{
    UpdateState,
    feed::offered,
    record::{self, Record},
    stage::{Download, Offer, Stage},
};
use crate::application::{self, Backend};

const PUBLIC_KEY: &str = include_str!("../../update-release/tests/fixtures/public-key.txt");
const SIGNATURE: &str = include_str!("../../update-release/tests/fixtures/apple-silicon.sig");
pub(super) const PACKAGE: &[u8] =
    include_bytes!("../../update-release/tests/fixtures/package.tar.gz");

/// What the release tool writes for a version 2.0.0 that needs `minimum_mac_os`.
pub(super) fn released_feed(minimum_mac_os: &str) -> serde_json::Value {
    Release {
        version: Version::new(2, 0, 0),
        public_key: PUBLIC_KEY,
        minimum_mac_os,
    }
    .feed(&[Package {
        target: Target::MacAppleSilicon,
        bytes: PACKAGE.to_vec(),
        signature: SIGNATURE.to_owned(),
    }])
    .unwrap()
}

pub(super) fn updating_app() -> App<MockRuntime> {
    build(mock_context(noop_assets()), application::fixture::backend())
}

pub(super) fn prepared_app() -> App<MockRuntime> {
    let app = updating_app();
    finish_download(&app);

    app
}

/// An app told of version 2.0.0, which it has not downloaded.
pub(super) fn offering_app() -> App<MockRuntime> {
    let app = updating_app();
    offer(&app);

    app
}

pub(super) fn offered_update(app: &App<MockRuntime>) -> Update {
    let feed = released_feed("13.3").to_string();

    offered(app.handle(), Target::MacAppleSilicon, feed.as_bytes())
        .unwrap()
        .unwrap()
}

fn build(mut context: Context<MockRuntime>, backend: Backend) -> App<MockRuntime> {
    context.config_mut().plugins.0.insert(
        "updater".into(),
        json!({"pubkey":PUBLIC_KEY,"requireSignedVersion":true}),
    );

    application::fixture::builder(backend)
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .build(context)
        .unwrap()
}

fn offer(app: &App<MockRuntime>) {
    let update = offered_update(app);
    rest_with(app, Offer::Installable(update));
}

fn finish_download(app: &App<MockRuntime>) {
    let update = offered_update(app);
    let bytes = Arc::new(PACKAGE.to_vec());
    rest_with(app, Offer::Downloaded(Download { update, bytes }));
}

fn rest_with(app: &App<MockRuntime>, offer: Offer) {
    let mut coordinator = UpdateState::of(app.handle());
    coordinator.target = Some(Target::MacAppleSilicon);
    coordinator.settle(|_| (offer, None));
}

pub(super) fn downloaded(app: &App<MockRuntime>) -> Download {
    match &UpdateState::of(app.handle()).stage {
        Stage::Resting {
            offer: Offer::Downloaded(download),
            ..
        } => download.clone(),
        _ => panic!("no download waits to be installed"),
    }
}

pub(super) fn tamper_with_the_prepared_download(app: &App<MockRuntime>) {
    match &mut UpdateState::of(app.handle()).stage {
        Stage::Preparing(download) => download.bytes = Arc::new(b"tampered".to_vec()),
        _ => panic!("no update is prepared"),
    }
}

pub(super) struct PersistenceFixture {
    pub(super) app: App<MockRuntime>,
    directory: tempfile::TempDir,
}

impl PersistenceFixture {
    pub(super) fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let isolated = directory.path().canonicalize().unwrap();
        let mut context = mock_context(noop_assets());
        context.config_mut().identifier = isolated.to_str().unwrap().to_owned();
        let backend = Backend {
            environment: Environment::from_iter([("HOME", "/home"), ("APPDATA", "/home")]),
            ..application::fixture::backend()
        };
        let app = build(context, backend);
        assert_eq!(crate::data_folder::of(app.handle()).unwrap(), isolated);
        assert_eq!(
            crate::data_folder::of_reviews(app.handle()).unwrap(),
            isolated
        );

        Self { app, directory }
    }

    pub(super) fn with_download() -> Self {
        let fixture = Self::new();
        finish_download(&fixture.app);

        fixture
    }

    pub(super) fn after_installing(version: &str) -> Self {
        let fixture = Self::new();
        std::fs::write(fixture.path("trunk-prefs.json"), "{}").unwrap();
        drop(trunk_review::reviewdb::open(fixture.directory.path()).unwrap());
        record::save(
            fixture.directory.path(),
            &Record {
                installing: Some(version.parse().unwrap()),
            },
        )
        .unwrap();

        fixture
    }

    pub(super) fn path(&self, name: &str) -> std::path::PathBuf {
        self.directory.path().join(name)
    }

    pub(super) fn installing(&self) -> Option<String> {
        let record = record::load(self.directory.path()).unwrap();

        record.installing.map(|version| version.to_string())
    }

    pub(super) fn ordinary_work_is_allowed(&self) -> bool {
        self.app
            .state::<crate::activity::ActivityState>()
            .acquire()
            .is_ok()
    }
}

pub(super) fn offline() -> TrunkError {
    TrunkError::new(Code::UpdateUndelivered, "offline")
}
