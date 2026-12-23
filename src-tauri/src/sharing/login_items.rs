use tokio::process::Command;
use trunk_git::child;
use trunk_git::error::{Code, TrunkError};

pub(crate) async fn open_login_items() -> Result<(), TrunkError> {
    let unopened = |why: String| {
        TrunkError::new(
            Code::SettingsNotOpened,
            format!("System Settings could not be opened: {why}"),
        )
    };
    let status = Command::from(child::command("/usr/bin/open"))
        .arg("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
        .status()
        .await
        .map_err(|error| unopened(error.to_string()))?;

    if !status.success() {
        return Err(unopened(status.to_string()));
    }

    Ok(())
}
