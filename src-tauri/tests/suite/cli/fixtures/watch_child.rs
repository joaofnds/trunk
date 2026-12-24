use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::common::context::TestContext;

/// A running `trunk review watch` child whose stdout arrives line by line
/// over a channel, so a test can wait on output with a deadline while the
/// process itself blocks on the store's doorbell.
pub(crate) struct WatchChild {
    pub child: Child,
    pub lines: std::sync::mpsc::Receiver<String>,
}

impl WatchChild {
    pub(crate) fn spawn(ctx: &TestContext) -> Self {
        Self::spawn_with(ctx, &["review", "watch"])
    }

    pub(crate) fn spawn_json(ctx: &TestContext) -> Self {
        Self::spawn_with(ctx, &["review", "watch", "--json"])
    }

    pub(crate) fn spawn_with(ctx: &TestContext, args: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_trunk"))
            .args(args)
            .current_dir(ctx.repo_path())
            .env("TRUNK_DATA_DIR", ctx.data_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();

        let stdout = child.stdout.take().unwrap();
        let (sender, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(stdout).lines() {
                let Ok(line) = line else { return };
                if sender.send(line).is_err() {
                    return;
                }
            }
        });

        let watch = Self { child, lines };
        assert!(
            watch
                .next_line(Duration::from_secs(10))
                .is_some_and(|l| l.starts_with("# watching")),
            "the readiness line must come first",
        );
        watch
    }

    pub(crate) fn next_line(&self, timeout: Duration) -> Option<String> {
        self.lines.recv_timeout(timeout).ok()
    }

    /// The next `--json` event, parsed, failing the test when none arrives.
    pub(crate) fn next_event(&self) -> serde_json::Value {
        serde_json::from_str(&self.next_line(Duration::from_secs(10)).unwrap()).unwrap()
    }
}

impl Drop for WatchChild {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
