use serde::Deserialize;
use tauri::ipc::{Invoke, InvokeBody, InvokeError, InvokeMessage};
use tauri::{Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use crate::activity::{Activity, SAVES_TABS};
use crate::data_folder;
use crate::preferences::{Preferences, TabSave};

/// Admitted at IPC dispatch so restore and exit see the lease even if the worker has
/// yet to start. The usual async command wrapper first admits in its task.
pub(crate) fn prefs_set_tabs<R: Runtime>(invoke: Invoke<R>) -> bool {
    let (activity, save) = match accept(&invoke.message) {
        Ok(accepted) => accepted,
        Err(refused) => {
            invoke.resolver.respond::<()>(Err(refused));
            return true;
        }
    };

    let app = invoke.message.webview_ref().app_handle().clone();
    let worker = activity.spawn_blocking(move || {
        let data_dir = data_folder::of(&app)?;
        app.state::<Preferences>().save_tabs(&data_dir, save)
    });
    invoke.resolver.respond_async(async move {
        worker
            .await
            .map_err(|error| TrunkError::new(Code::SpawnError, error.to_string()))?
            .map_err(InvokeError::from)
    });

    true
}

fn accept<R: Runtime>(message: &InvokeMessage<R>) -> Result<(Activity, TabSave), InvokeError> {
    let activity = Activity::for_invoke(message, SAVES_TABS)?;
    let InvokeBody::Json(payload) = message.payload() else {
        return Err(TrunkError::new(Code::InvalidArgs, "Expected a JSON tab snapshot").into());
    };

    let save = TabSave::deserialize(payload)
        .map_err(|error| TrunkError::new(Code::InvalidArgs, error.to_string()))?;

    Ok((activity, save))
}
