//! What a signal that tells Trunk to end does to the `ssh` it started.

use tauri::{AppHandle, Runtime};
use tokio::signal::unix::{Signal, SignalKind, signal};

/// From now on, a signal that tells this process to end first ends every `ssh`
/// the app started, as `leave` does, and then ends the process as it would have.
///
/// The signals are an interrupt from the terminal, a request to terminate, and a
/// hangup. Each `ssh` leads a process group of its own, so none of them reaches
/// it, and one that still waits to connect would outlast the app. They are waited
/// for by the time this returns.
pub fn leave_when_told_to_end<R: Runtime>(app: &AppHandle<R>) {
    let mut told = match ToldToEnd::waited_for() {
        Ok(told) => told,
        Err(e) => {
            eprintln!("a signal that ends Trunk will leave its ssh running: {e}");
            return;
        }
    };
    let app = app.clone();

    tauri::async_runtime::spawn(async move {
        let signal = told.first().await;

        super::leave(&app);
        end_by(signal);
    });
}

/// The signals that tell a process to end.
struct ToldToEnd {
    interrupt: Signal,
    terminate: Signal,
    hangup: Signal,
}

impl ToldToEnd {
    fn waited_for() -> std::io::Result<Self> {
        let runtime = tauri::async_runtime::handle();
        let _within = runtime.inner().enter();

        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
            hangup: signal(SignalKind::hangup())?,
        })
    }

    /// The first of them to arrive.
    async fn first(&mut self) -> SignalKind {
        tokio::select! {
            _ = self.interrupt.recv() => SignalKind::interrupt(),
            _ = self.terminate.recv() => SignalKind::terminate(),
            _ = self.hangup.recv() => SignalKind::hangup(),
        }
    }
}

/// End this process by `signal`, so whatever started it reads the status it
/// would have read had the signal not been waited for.
fn end_by(signal: SignalKind) {
    // SAFETY: both calls take a signal number tokio handed out, and neither
    // touches memory of ours.
    unsafe {
        libc::signal(signal.as_raw_value(), libc::SIG_DFL);
        libc::raise(signal.as_raw_value());
    }
}
