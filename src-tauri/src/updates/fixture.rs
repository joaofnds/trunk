use std::sync::{Arc, Mutex};

use serde_json::json;
use tauri::Manager;
use tauri_plugin_updater::Update;
use trunk_git::environment::Environment;
use trunk_update_release::TargetPolicy;

use super::{
    UpdateState,
    feed::{Artifact, Candidate, configured_updater},
    installation::Installation,
    record::{self, Intent, Record},
};

const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEE0OUVGNDc0NkZBNkU2RDcKUldUWDVxWnZkUFNlcERHV2cyYno4bjZBclFuQk13Z1FLMWdlVm9zb3JjYkx6Y3VuRCtLSitjWWU=";
const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUWDVxWnZkUFNlcFBGMnpzanZQL0wvVFF0QkxSbldSdmFxKzRvbUsxVUV1Z3RRcC9VU3JHaUkxdjc2MnNEeTNpZDNhb3I3YlJDOUVUeWVvdDZsTUhIcldvWjVoalVNMVFjPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzkxNjQ5MDUxCWZpbGU6cGF5bG9hZAl2ZXJzaW9uOjIuMC4wCkREcTJDTE9FbDVjUW1DMmVKUkhsblpQVlZpT1pzdTFDanBQS1FvZWk0QS9YQmZrRHFHTzBCK1FNcmNySGdFUTVxVjNtbmU3NXRkRldoSnBxVVhoOUFBPT0=";

pub(super) fn prepared_app() -> tauri::App<tauri::test::MockRuntime> {
    use tauri::test::{mock_builder, mock_context, noop_assets};
    let mut context = mock_context(noop_assets());
    context.config_mut().plugins.0.insert(
        "updater".into(),
        json!({"pubkey":PUBLIC_KEY,"requireSignedVersion":true}),
    );
    let app = mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(crate::activity::ActivityState::default())
        .manage(UpdateState::default())
        .manage(Environment::default())
        .manage(crate::state::RepoState(Mutex::default()))
        .manage(crate::state::CommitCache::new(
            crate::state::GraphCache::default(),
        ))
        .build(context)
        .unwrap();
    let update = signed_update(&app);
    {
        let mut coordinator = UpdateState::of(app.handle());
        coordinator.status.eligible = true;
        coordinator.status.adopted = true;
        coordinator.status.version = Some("2.0.0".into());
        coordinator.installation = Some(Installation {
            target: "darwin-aarch64".into(),
            path: "/Applications/Trunk.app/Contents/MacOS/trunk".into(),
        });
        coordinator.candidate = Some(Candidate {
            update,
            artifact: Artifact {
                hash: trunk_update_release::sha256(b"test"),
                size: 4,
            },
        });
        coordinator.bytes = Some(Arc::new(b"test".to_vec()));
        coordinator.settle(None);
    }
    app
}

/// The release `2.0.0`, whose artifact holds `test`, as the feed offers it.
fn signed_update(app: &tauri::App<tauri::test::MockRuntime>) -> Update {
    let policy = TargetPolicy {
        public_key: PUBLIC_KEY.into(),
        minimum_os_version: "13.0".into(),
        acceptance_record: "unused".into(),
    };
    let update = configured_updater(app.handle(), "darwin-aarch64", &policy)
        .unwrap()
        .restore_update(json!({"version":"2.0.0","platforms":{"darwin-aarch64":{
            "url":"https://github.com/joaofnds/trunk/releases/download/v2.0.0/test.app.tar.gz",
            "signature":SIGNATURE
        }}}))
        .unwrap()
        .unwrap();
    update.verify(b"test").unwrap();

    update
}

pub(super) struct PersistenceFixture {
    pub(super) app: tauri::App<tauri::test::MockRuntime>,
    directory: tempfile::TempDir,
}

impl PersistenceFixture {
    pub(super) fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let isolated = directory.path().canonicalize().unwrap();
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context.config_mut().identifier = isolated.to_str().unwrap().to_owned();
        let app = tauri::test::mock_builder()
            .manage(crate::activity::ActivityState::default())
            .manage(UpdateState::default())
            .manage(Environment::from_iter([
                ("HOME", "/home"),
                ("APPDATA", "/home"),
            ]))
            .build(context)
            .unwrap();
        assert_eq!(crate::data_folder::of(app.handle()).unwrap(), isolated);
        assert_eq!(
            crate::data_folder::of_reviews(app.handle()).unwrap(),
            isolated
        );

        Self { app, directory }
    }

    pub(super) fn with_intent() -> Self {
        let fixture = Self::new();
        std::fs::write(fixture.path("trunk-prefs.json"), "{}").unwrap();
        drop(trunk_review::reviewdb::open(fixture.directory.path()).unwrap());
        let intent = Intent {
            from_version: "0.1.0".into(),
            to_version: fixture.app.package_info().version.to_string(),
            target: "darwin-aarch64".into(),
            artifact_sha256: trunk_update_release::sha256(b"test"),
        };
        record::save(
            fixture.directory.path(),
            &Record {
                adopted_for: None,
                intent: Some(intent),
            },
        )
        .unwrap();

        fixture
    }

    pub(super) fn path(&self, name: &str) -> std::path::PathBuf {
        self.directory.path().join(name)
    }

    pub(super) fn intent(&self) -> Intent {
        record::load(self.directory.path()).unwrap().intent.unwrap()
    }

    pub(super) fn ordinary_work_is_allowed(&self) -> bool {
        self.app
            .state::<crate::activity::ActivityState>()
            .acquire()
            .is_ok()
    }
}
