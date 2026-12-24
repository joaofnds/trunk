use super::context::TestContext;
use super::fifo::make_fifo;
use super::program::write_program;
use super::serve::waiting::before_the_deadline;

/// A process a hook started in the background, holding git's output open for as
/// long as the directory it watches exists, which [`LeftRunning::release`] or the
/// drop removes.
pub(crate) struct LeftRunning {
    gate: tempfile::TempDir,
}

impl LeftRunning {
    pub(crate) fn release(self) {
        self.gate.close().unwrap();
    }
}

/// A hook that says it has started, then waits to be let go. Only its first run
/// pauses, since git runs some hooks, such as `reference-transaction`, several times
/// in one command.
pub(crate) struct PausedHook {
    fifos: tempfile::TempDir,
}

impl PausedHook {
    pub(crate) fn install(ctx: &TestContext, name: &str) -> Self {
        let fifos = tempfile::tempdir().unwrap();
        for fifo in ["started", "go"] {
            make_fifo(&fifos.path().join(fifo));
        }
        let hook = Self { fifos };
        ctx.install_hook(
            name,
            &format!(
                "mkdir '{}' 2>/dev/null || exit 0\necho started > '{}'\nread line < '{}'",
                hook.fifo("ran").display(),
                hook.fifo("started").display(),
                hook.fifo("go").display()
            ),
        );

        hook
    }

    fn fifo(&self, name: &str) -> std::path::PathBuf {
        self.fifos.path().join(name)
    }

    pub(crate) fn wait_until_started(&self) {
        std::fs::read_to_string(self.fifo("started")).unwrap();
    }

    pub(crate) fn let_go(&self) {
        std::fs::write(self.fifo("go"), "go\n").unwrap();
    }

    /// Lets the hook go from a thread of its own, so a hook that something
    /// killed meanwhile leaves that thread waiting rather than the test. The thread
    /// opens the fifo without creating it: once the test has removed the fifos, a
    /// write that creates would leave a file named `go` behind, and with it the
    /// directory the removal could no longer empty.
    pub(crate) fn let_go_if_still_running(&self) {
        let go = self.fifo("go");
        std::thread::spawn(move || {
            std::fs::OpenOptions::new()
                .write(true)
                .open(go)
                .and_then(|mut fifo| std::io::Write::write_all(&mut fifo, b"go\n"))
        });
    }
}

/// A merge driver that says it has started, records what its standard input is and
/// what one read from it returns, and leaves the file as the checked-out side has it.
pub(crate) struct RecordingMergeDriver {
    files: tempfile::TempDir,
}

impl RecordingMergeDriver {
    /// Have git merge every path whose `merge` attribute is `name` through the driver.
    pub(crate) fn install(ctx: &TestContext, name: &str) -> Self {
        let files = tempfile::tempdir().unwrap();
        make_fifo(&files.path().join("started"));
        let driver = Self { files };
        let script = format!(
            "#!/bin/sh\necho started > '{}'\nif [ /dev/stdin -ef /dev/null ]; then input=/dev/null; else input='something else'; fi\nIFS= read -r line\nprintf 'standard input is %s and one read returned [%s]' \"$input\" \"$line\" > '{}'\n",
            driver.file("started").display(),
            driver.file("record").display()
        );
        write_program(&driver.file("driver"), &script);
        let mut config = ctx.repo().config().unwrap();
        config
            .set_str(
                &format!("merge.{name}.driver"),
                &driver.file("driver").display().to_string(),
            )
            .unwrap();

        driver
    }

    fn file(&self, name: &str) -> std::path::PathBuf {
        self.files.path().join(name)
    }

    pub(crate) fn wait_until_started(&self) {
        let started = self.file("started");
        before_the_deadline("the merge driver starts", move || {
            std::fs::read_to_string(started)
        })
        .unwrap();
    }

    /// What the driver wrote down. Read it once the merge has finished.
    pub(crate) fn record(&self) -> String {
        std::fs::read_to_string(self.file("record")).unwrap()
    }
}

impl TestContext {
    pub(crate) fn install_hook(&self, name: &str, script: &str) {
        let hook = self.repo_path().join(".git").join("hooks").join(name);
        write_program(&hook, &format!("#!/bin/sh\n{script}\n"));
    }

    /// Installs a `name` hook that starts a process in the background and exits.
    /// Every process each run of the hook starts watches the same directory, so
    /// removing it ends them all, however many runs there were.
    pub(crate) fn install_hook_leaving_a_process_running(&self, name: &str) -> LeftRunning {
        let gate = tempfile::tempdir().unwrap();
        let quoted = gate.path().display().to_string().replace('\'', r"'\''");
        self.install_hook(
            name,
            &format!("(while [ -d '{quoted}' ]; do sleep 0.05; done) &"),
        );
        LeftRunning { gate }
    }
}
