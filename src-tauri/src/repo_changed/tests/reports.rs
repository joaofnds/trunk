use std::sync::mpsc::{self, Receiver};

use tauri::Listener as _;
use tauri::test::MockRuntime;

use crate::repo_changed::{REPO_CHANGED, RepoChanged};

/// Every change `app` tells its windows of from now on.
pub(crate) fn reported_changes(app: &tauri::App<MockRuntime>) -> Receiver<RepoChanged> {
    let (heard, changes) = mpsc::channel();
    app.listen(REPO_CHANGED.name, move |event| {
        let _ = heard.send(serde_json::from_str(event.payload()).unwrap());
    });

    changes
}
