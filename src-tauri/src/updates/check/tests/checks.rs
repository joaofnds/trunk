use trunk_git::error::TrunkError;
use trunk_update_release::Target;

use crate::updates::check::check_with_sources;
use crate::updates::fixture::updating_app;
use crate::updates::{UpdateState, UpdateStatus};

const NEWER: &[u8] = br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false}"#;

pub(super) fn copy_without_an_offer() -> tauri::App<tauri::test::MockRuntime> {
    let app = updating_app();
    UpdateState::of(app.handle()).target = Some(Target::MacAppleSilicon);

    app
}

pub(super) fn check_after(
    app: &tauri::App<tauri::test::MockRuntime>,
    refusal: TrunkError,
) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::block_on(check_with_sources(
        app.handle().clone(),
        |_| async { Ok(NEWER.to_vec()) },
        |_, _, _| async { Err(refusal) },
    ))
}
