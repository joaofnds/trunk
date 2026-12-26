use std::process::{Child, Command, Stdio};

use crate::cli::fixtures::watch_output::WatchOutput;
use crate::common::context::TestContext;

pub(crate) struct WatchChild {
    child: Child,
    pub printed: WatchOutput,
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

        let printed = WatchOutput::of(child.stdout.take().unwrap());
        let watch = Self { child, printed };
        watch.printed.says_it_is_watching();
        watch
    }

    pub(crate) fn next_event(&self) -> serde_json::Value {
        serde_json::from_str(&self.printed.next_line().unwrap()).unwrap()
    }
}

impl Drop for WatchChild {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
