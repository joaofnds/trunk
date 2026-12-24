//! Rereading a repository's refs with no background fetch writing them.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{OperationKind, RemoteOps};

pub(crate) struct RefReconciliation<'a> {
    running: &'a Mutex<RemoteOps>,
    common: PathBuf,
}

impl Drop for RefReconciliation<'_> {
    fn drop(&mut self) {
        let mut running = self.running.lock().unwrap();
        let readers = running.ref_reconciliations.get_mut(&self.common).unwrap();
        *readers -= 1;
        if *readers == 0 {
            running.ref_reconciliations.remove(&self.common);
        }
    }
}

/// Await the executing owner and exclude a new background job through reconciliation.
///
/// # Panics
///
/// Panics when the registry lock is poisoned.
pub(crate) async fn wait_background_idle<'a>(
    running: &'a Mutex<RemoteOps>,
    common: &Path,
) -> RefReconciliation<'a> {
    RemoteOps::until(running, |registry| {
        let busy = registry.operations.values().any(|operation| {
            operation.common == common && operation.kind == OperationKind::Background
        });
        if busy {
            return None;
        }

        *registry
            .ref_reconciliations
            .entry(common.to_path_buf())
            .or_default() += 1;
        Some(())
    })
    .await;

    RefReconciliation {
        running,
        common: common.to_path_buf(),
    }
}
