use std::fs;
use std::process::{Command, Output};

use serde_json::json;

use super::PACKAGE;

pub(crate) struct ReleaseFolder(tempfile::TempDir);

impl ReleaseFolder {
    pub(crate) fn updating(targets: &[&str]) -> Self {
        let folder = Self(tempfile::tempdir().unwrap());
        folder.write("targets.json", json!(targets).to_string());
        folder.write(
            "tauri.conf.json",
            json!({
                "bundle": {"macOS": {"minimumSystemVersion": "13.3"}},
                "plugins": {"updater": {"pubkey": include_str!("../fixtures/public-key.txt")}},
            })
            .to_string(),
        );

        folder
    }

    pub(crate) fn with_signed_package(self) -> Self {
        self.write(PACKAGE, include_bytes!("../fixtures/package.tar.gz"));
        self.write(
            &format!("{PACKAGE}.sig"),
            include_bytes!("../fixtures/apple-silicon.sig"),
        );

        self
    }

    pub(crate) fn write(&self, name: &str, contents: impl AsRef<[u8]>) {
        fs::write(self.0.path().join(name), contents).unwrap();
    }

    pub(crate) fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_trunk-update-release"))
            .current_dir(self.0.path())
            .args(args)
            .output()
            .unwrap()
    }
}
