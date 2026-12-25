//! The instance's own directory and how long the instance lives.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Runtime};
use trunk_git::environment::Environment;

use super::{Result, native};
use crate::idle::Idle;

/// How long an instance waits for its next request before it quits. A launcher
/// that never sends `quit`, such as an agent session that ended, would otherwise
/// leave the hidden app and its web processes running until the user finds them.
pub(super) const IDLE_LIMIT: Duration = Duration::from_mins(15);

/// The instance's directory, and whether it goes at exit because nobody will
/// read it again: the instance quit for idleness, or its launcher asked.
pub(super) static INSTANCE_DIR: OnceLock<PathBuf> = OnceLock::new();
pub(super) static DISCARD_AT_EXIT: AtomicBool = AtomicBool::new(false);

/// The instance's directory, refused unless the user owns it and nobody else
/// can enter it, because whoever reaches the socket drives the app.
pub(super) fn instance_dir(environment: &Environment) -> Result<PathBuf> {
    let dir = environment
        .path("TRUNK_DRIVE_DIR")
        .ok_or("the drive build needs TRUNK_DRIVE_DIR, the instance's private directory")?;
    let meta = std::fs::metadata(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;

    if meta.uid() != effective_uid() || meta.permissions().mode() & 0o077 != 0 {
        return Err(format!(
            "{} must belong to the user and be closed to everyone else (0700)",
            dir.display()
        )
        .into());
    }
    Ok(dir)
}

#[expect(
    clippy::disallowed_methods,
    reason = "an instance is idle by the real clock"
)]
pub(super) fn hear(idle: &Mutex<Idle>) {
    idle.lock().expect("the idle lock").heard(Instant::now());
}

/// Quits once the instance has heard no request for `IDLE_LIMIT`.
#[expect(
    clippy::disallowed_methods,
    reason = "an instance is idle by the real clock"
)]
pub(super) fn quit_when_idle<R: Runtime>(app: AppHandle<R>, idle: Arc<Mutex<Idle>>) {
    std::thread::spawn(move || {
        loop {
            let remaining = idle
                .lock()
                .expect("the idle lock")
                .remaining(Instant::now());
            let Some(wait) = remaining else { break };
            std::thread::sleep(wait);
        }

        eprintln!(
            "drive: no request in {} minutes, so the instance quits",
            IDLE_LIMIT.as_secs() / 60
        );
        DISCARD_AT_EXIT.store(true, Ordering::Relaxed);
        app.exit(0);
    });
}

/// Lets go of what the instance holds outside its process, after the app's last
/// preference save: its clipboard, and its directory when it quit for idleness
/// or its launcher asked for that.
pub(crate) fn let_go_at_exit() {
    native::release_clipboard();
    if !DISCARD_AT_EXIT.load(Ordering::Relaxed) {
        return;
    }

    if let Some(dir) = INSTANCE_DIR.get()
        && let Err(e) = std::fs::remove_dir_all(dir)
    {
        eprintln!("drive: {} stays behind: {e}", dir.display());
    }
}

pub(super) fn effective_uid() -> u32 {
    // SAFETY: geteuid has no preconditions and cannot fail.
    unsafe { libc::geteuid() }
}
