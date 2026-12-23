//! Admitting a command as the window invokes it.

use tauri::ipc::{CommandArg, CommandItem, InvokeBody, InvokeError, InvokeMessage};
use tauri::{Manager, Runtime};

use super::admission::Request;
use super::{Activity, ActivityState, UpdatePermit};

impl Activity {
    pub(crate) fn for_invoke<R: Runtime>(
        message: &InvokeMessage<R>,
        command: &str,
    ) -> Result<Self, InvokeError> {
        let request = Request::Command {
            name: command,
            permit: permit(message.payload()),
        };

        message
            .webview_ref()
            .state::<ActivityState>()
            .admit(&request)
            .map_err(InvokeError::from)
    }
}

impl<'de, R: Runtime> CommandArg<'de, R> for Activity {
    fn from_command(item: CommandItem<'de, R>) -> Result<Self, InvokeError> {
        Self::for_invoke(item.message, item.name)
    }
}

fn permit(payload: &InvokeBody) -> Option<UpdatePermit> {
    let InvokeBody::Json(payload) = payload else {
        return None;
    };

    payload
        .get("__updatePermit")
        .and_then(serde_json::Value::as_str)
        .map(UpdatePermit::from)
}
