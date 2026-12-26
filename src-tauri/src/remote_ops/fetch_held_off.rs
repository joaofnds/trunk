use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{OperationKind, RemoteOps};

pub(crate) struct FetchHeldOff<'a> {
    running: &'a Mutex<RemoteOps>,
    common: PathBuf,
}

impl Drop for FetchHeldOff<'_> {
    fn drop(&mut self) {
        let mut running = self.running.lock().unwrap();
        let holders = running.fetches_held_off.get_mut(&self.common).unwrap();
        *holders -= 1;
        if *holders == 0 {
            running.fetches_held_off.remove(&self.common);
        }
    }
}

/// Waits for a background fetch under way to end, and lets none start until the guard is
/// dropped.
pub(crate) async fn hold_fetch_off<'a>(
    running: &'a Mutex<RemoteOps>,
    common: &Path,
) -> FetchHeldOff<'a> {
    RemoteOps::until(running, |registry| {
        let busy = registry.operations.values().any(|operation| {
            operation.common == common && operation.kind == OperationKind::Background
        });
        if busy {
            return None;
        }

        *registry
            .fetches_held_off
            .entry(common.to_path_buf())
            .or_default() += 1;
        Some(())
    })
    .await;

    FetchHeldOff {
        running,
        common: common.to_path_buf(),
    }
}
