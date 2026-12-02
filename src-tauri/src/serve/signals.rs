//! The signals that end the server from outside its stream.

use std::sync::Arc;

use tokio::signal::unix::{Signal, SignalKind, signal};

use super::Session;

/// SIGTERM, SIGINT and SIGHUP, held from the moment `listen` returns, so that none of
/// them ends the process the way it would by default.
pub struct Signals {
    terminate: Signal,
    interrupt: Signal,
    hangup: Signal,
}

impl Signals {
    pub fn listen() -> std::io::Result<Self> {
        tauri::async_runtime::block_on(async {
            Ok(Self {
                terminate: signal(SignalKind::terminate())?,
                interrupt: signal(SignalKind::interrupt())?,
                hangup: signal(SignalKind::hangup())?,
            })
        })
    }

    /// End `session` on the first signal, as the end of its input does, and exit at
    /// once on the second, whatever is still running.
    pub fn end(mut self, session: Arc<Session>) {
        tauri::async_runtime::spawn(async move {
            self.next().await;
            session.end();
            self.next().await;
            std::process::exit(1);
        });
    }

    async fn next(&mut self) {
        tokio::select! {
            _ = self.terminate.recv() => {}
            _ = self.interrupt.recv() => {}
            _ = self.hangup.recv() => {}
        }
    }
}
