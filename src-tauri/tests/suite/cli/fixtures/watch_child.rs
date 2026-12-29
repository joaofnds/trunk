use std::process::{Child, Stdio};

use crate::cli::fixtures::binary::spawn_review;
use crate::cli::fixtures::watch_output::WatchOutput;
use crate::common::context::TestContext;

pub(crate) struct WatchChild {
    child: Child,
    pub printed: WatchOutput,
}

impl WatchChild {
    pub(crate) fn spawn(context: &TestContext) -> Self {
        Self::spawn_with(context, &["watch"])
    }

    pub(crate) fn spawn_json(context: &TestContext) -> Self {
        Self::spawn_with(context, &["watch", "--json"])
    }

    fn spawn_with(context: &TestContext, args: &[&str]) -> Self {
        let mut child = spawn_review(context, args, Stdio::null());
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
