use std::path::Path;

/// A barrier a git hook or helper script waits on. The script writes `started`, which
/// lets the test go on, and then blocks on `release`, so only a cancel ends it. Dropping
/// the barrier writes `started` itself, so a test whose pull ended before the script
/// ran fails instead of waiting on a reader nobody will wake.
#[cfg(unix)]
pub struct ScriptBarrier {
    pub dir: tempfile::TempDir,
}

#[cfg(unix)]
impl ScriptBarrier {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for fifo in ["started", "release"] {
            let path = std::ffi::CString::new(dir.path().join(fifo).to_str().unwrap()).unwrap();
            // SAFETY: `path` is a NUL-terminated string that outlives the call.
            assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        }
        Self { dir }
    }

    pub fn write_script(&self, path: &Path, after_release: &str) {
        std::fs::write(
            path,
            format!(
                "#!/bin/sh\necho started > {}\nread _ < {}\n{after_release}",
                shell_quote(&self.dir.path().join("started")),
                shell_quote(&self.dir.path().join("release")),
            ),
        )
        .unwrap();
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
    }

    pub fn release(&self) {
        std::fs::write(self.dir.path().join("release"), "\n").unwrap();
    }

    pub fn wait_started(&self) -> impl FnOnce() + Send + 'static {
        let started = self.dir.path().join("started");
        move || {
            std::fs::read(started).unwrap();
        }
    }
}

#[cfg(unix)]
impl Drop for ScriptBarrier {
    fn drop(&mut self) {
        use std::os::unix::fs::OpenOptionsExt;
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(self.dir.path().join("started"));
    }
}

#[cfg(unix)]
pub fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}
