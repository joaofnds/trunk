use std::sync::Mutex;

use super::targets::repo;
use crate::remote_ops::RemoteOps;

pub(super) async fn waits_behind_background<F: std::future::Future + Unpin>(
    running: &Mutex<RemoteOps>,
    user: &mut F,
) -> bool {
    tokio::select! {
        biased;
        _ = user => false,
        () = RemoteOps::until_waiting(running, repo().path) => true,
    }
}
