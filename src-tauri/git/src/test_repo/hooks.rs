use std::fs;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::PathBuf;
use std::thread;

use tempfile::TempDir;

use super::fifo::make_fifo;
use super::program::write_program;
use super::repository::TestRepository;
use super::waiting::before_the_deadline;
use crate::shell_word::shell_word;

pub struct LeftRunning {
    gate: TempDir,
}

impl LeftRunning {
    /// # Panics
    ///
    /// When the hook cannot be let go.
    pub fn release(self) {
        self.gate.close().unwrap();
    }
}

/// A hook that says it has started, then waits to be let go. Only its first run
/// pauses, since git runs some hooks, such as `reference-transaction`, several times
/// in one command.
pub struct PausedHook {
    fifos: TempDir,
}

impl PausedHook {
    /// # Panics
    ///
    /// When the hook cannot be written.
    #[must_use]
    pub fn install(repository: &TestRepository, name: &str) -> Self {
        let fifos = tempfile::tempdir().unwrap();
        for fifo in ["started", "go"] {
            make_fifo(&fifos.path().join(fifo));
        }
        let hook = Self { fifos };
        repository.install_hook(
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

    fn fifo(&self, name: &str) -> PathBuf {
        self.fifos.path().join(name)
    }

    /// # Panics
    ///
    /// When the hook cannot be heard.
    pub fn wait_until_started(&self) {
        fs::read_to_string(self.fifo("started")).unwrap();
    }

    /// # Panics
    ///
    /// When the hook cannot be told.
    pub fn let_go(&self) {
        fs::write(self.fifo("go"), "go\n").unwrap();
    }

    /// Lets the hook go from a thread of its own, so a hook that something
    /// killed meanwhile leaves that thread waiting rather than the test. The thread
    /// opens the fifo without creating it: once the test has removed the fifos, a
    /// write that creates would leave a file named `go` behind, and with it the
    /// directory the removal could no longer empty.
    pub fn let_go_if_still_running(&self) {
        let go = self.fifo("go");
        thread::spawn(move || {
            OpenOptions::new()
                .write(true)
                .open(go)
                .and_then(|mut fifo| fifo.write_all(b"go\n"))
        });
    }
}

pub struct RecordingMergeDriver {
    files: TempDir,
}

impl RecordingMergeDriver {
    /// # Panics
    ///
    /// When the driver or the setting that names it cannot be written.
    #[must_use]
    pub fn install(repository: &TestRepository, name: &str) -> Self {
        let files = tempfile::tempdir().unwrap();
        make_fifo(&files.path().join("started"));
        let driver = Self { files };
        let script = format!(
            "#!/bin/sh\necho started > '{}'\nif [ /dev/stdin -ef /dev/null ]; then input=/dev/null; else input='something else'; fi\nIFS= read -r line\nprintf 'standard input is %s and one read returned [%s]' \"$input\" \"$line\" > '{}'\n",
            driver.file("started").display(),
            driver.file("record").display()
        );
        write_program(&driver.file("driver"), &script);
        repository.set_config(&[(
            &format!("merge.{name}.driver"),
            &driver.file("driver").display().to_string(),
        )]);

        driver
    }

    fn file(&self, name: &str) -> PathBuf {
        self.files.path().join(name)
    }

    /// # Panics
    ///
    /// When it has not started within a minute.
    pub fn wait_until_started(&self) {
        let started = self.file("started");
        before_the_deadline("the merge driver starts", move || {
            fs::read_to_string(started)
        })
        .unwrap();
    }

    /// # Panics
    ///
    /// When it wrote no record.
    #[must_use]
    pub fn record(&self) -> String {
        fs::read_to_string(self.file("record")).unwrap()
    }
}

impl TestRepository {
    /// # Panics
    ///
    /// When the hook cannot be written.
    pub fn install_hook(&self, name: &str, script: &str) {
        let hook = self.repo_path().join(".git").join("hooks").join(name);
        write_program(&hook, &format!("#!/bin/sh\n{script}\n"));
    }

    /// # Panics
    ///
    /// When the hook cannot be written.
    #[must_use]
    pub fn install_hook_leaving_a_process_running(&self, name: &str) -> LeftRunning {
        let gate = tempfile::tempdir().unwrap();
        self.install_hook(
            name,
            &format!(
                "(while [ -d {} ]; do sleep 0.05; done) &",
                shell_word(gate.path())
            ),
        );
        LeftRunning { gate }
    }
}
