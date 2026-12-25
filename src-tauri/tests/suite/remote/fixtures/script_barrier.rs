use std::path::Path;

#[cfg(unix)]
use crate::common::context::TestContext;
#[cfg(unix)]
use crate::common::fifo::make_fifo;
#[cfg(unix)]
use crate::common::program::write_program;
#[cfg(unix)]
use crate::remote::fixtures::repo::set_config;

/// A barrier a git hook or helper script waits on. The script writes `started`, which
/// lets the test go on, and then blocks on `release`, so only a cancel ends it. Dropping
/// the barrier writes `started` itself, so a test whose pull ended before the script
/// ran fails instead of waiting on a reader nobody will wake.
#[cfg(unix)]
pub(crate) struct ScriptBarrier {
    pub dir: tempfile::TempDir,
}

#[cfg(unix)]
impl ScriptBarrier {
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for fifo in ["started", "release"] {
            make_fifo(&dir.path().join(fifo));
        }
        Self { dir }
    }

    pub(crate) fn write_script(&self, path: &Path, after_release: &str) {
        write_program(
            path,
            &format!(
                "#!/bin/sh\necho started > {}\nread _ < {}\n{after_release}",
                shell_quote(&self.dir.path().join("started")),
                shell_quote(&self.dir.path().join("release")),
            ),
        );
    }

    /// Holds the next fetch from `origin` before the remote answers it.
    pub(crate) fn hold_the_fetch(&self, ctx: &TestContext) {
        let upload_pack = self.dir.path().join("upload-pack");
        self.write_script(&upload_pack, "exec git-upload-pack \"$@\"\n");

        set_config(
            ctx,
            &[(
                "remote.origin.uploadpack",
                &upload_pack.display().to_string(),
            )],
        );
    }

    pub(crate) fn release(&self) {
        std::fs::write(self.dir.path().join("release"), "\n").unwrap();
    }

    pub(crate) fn wait_started(&self) -> impl FnOnce() + Send + 'static {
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
pub(crate) fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}
