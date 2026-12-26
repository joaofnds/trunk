use tauri_plugin_updater::Error;
use trunk_git::error::TrunkError;

use crate::updates::fixture::PersistenceFixture;
use crate::updates::install::{install_with, prepare};

pub(super) fn fail_with(error: Error) -> (PersistenceFixture, TrunkError) {
    let fixture = PersistenceFixture::with_download();
    let permit = prepare(fixture.app.handle(), "2.0.0").unwrap();

    let refused = install_with(fixture.app.handle(), "2.0.0", &permit, |_, _| Err(error));

    (fixture, refused.unwrap_err())
}
