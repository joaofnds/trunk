use std::path::PathBuf;

use trunk_git::environment::Environment;
use trunk_git::error::Code;

use crate::app_identity::RELEASED;
use crate::data_folder::of;

pub(super) fn settings_folder_under(environment: Environment) -> Result<PathBuf, Code> {
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context.config_mut().identifier = RELEASED.to_owned();
    let app = tauri::test::mock_builder()
        .manage(environment)
        .build(context)
        .unwrap();

    of(app.handle()).map_err(|refused| refused.code)
}
