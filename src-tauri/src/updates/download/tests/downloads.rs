use tauri::App;
use tauri::test::MockRuntime;
use trunk_git::error::TrunkError;

use crate::updates::UpdateStatus;
use crate::updates::download::download_with;

pub(super) fn download_answering(
    app: &App<MockRuntime>,
    answer: Result<Vec<u8>, TrunkError>,
) -> UpdateStatus {
    let download = download_with(app.handle().clone(), "2.0.0", |_, _| async { answer });

    tauri::async_runtime::block_on(download).unwrap()
}

pub(super) fn refusal_of(app: &App<MockRuntime>, version: &str) -> TrunkError {
    let download = download_with(app.handle().clone(), version, |_, _| async {
        panic!("a refused download asks for nothing")
    });

    tauri::async_runtime::block_on(download).err().unwrap()
}
