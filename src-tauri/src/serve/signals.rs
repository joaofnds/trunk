use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::signal::unix::{Signal, SignalKind, signal};

use super::Session;

const HELD: [libc::c_int; 3] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP];

/// Held from the moment `listen` returns, so that none of these signals ends the process
/// the way it would by default.
pub(crate) struct Signals {
    /// Set as each signal arrives, before `next` has heard it.
    came: Arc<AtomicBool>,
    terminate: Signal,
    interrupt: Signal,
    hangup: Signal,
}

impl Signals {
    pub(super) fn listen() -> std::io::Result<Self> {
        tauri::async_runtime::block_on(async { Self::of_this_runtime() })
    }

    /// For a caller the async runtime already runs, which `listen` would block.
    pub(crate) fn of_this_runtime() -> std::io::Result<Self> {
        let came = Arc::new(AtomicBool::new(false));
        for signal in HELD {
            note_arrivals(signal, Arc::clone(&came))?;
        }

        Ok(Self {
            came,
            terminate: signal(SignalKind::terminate())?,
            interrupt: signal(SignalKind::interrupt())?,
            hangup: signal(SignalKind::hangup())?,
        })
    }

    /// The second signal exits at once, whatever command is still running. The login
    /// shell asked for the terminal's `PATH` is stopped first, since it leads a session
    /// of its own and would outlive the server.
    pub(super) fn end(mut self, session: Arc<Session>) {
        tauri::async_runtime::spawn(async move {
            self.next().await;
            session.end();
            self.next().await;
            crate::shell_env::stop_background();
            std::process::exit(1);
        });
    }

    pub(super) async fn next(&mut self) {
        tokio::select! {
            _ = self.terminate.recv() => {}
            _ = self.interrupt.recv() => {}
            _ = self.hangup.recv() => {}
        }
    }

    /// Returns whether a signal came before, since one this caught and never heard would
    /// be lost when another program takes the process's place.
    pub(super) fn let_go(self) -> bool {
        for signal in HELD {
            // SAFETY: the default action runs no code of ours.
            unsafe {
                libc::signal(signal, libc::SIG_DFL);
            }
        }

        self.came.load(Ordering::SeqCst)
    }
}

fn note_arrivals(signal: libc::c_int, came: Arc<AtomicBool>) -> std::io::Result<()> {
    // SAFETY: the action only stores to an atomic, which a signal handler may do.
    unsafe { signal_hook_registry::register(signal, move || came.store(true, Ordering::SeqCst)) }?;

    Ok(())
}

#[cfg(test)]
mod tests;
