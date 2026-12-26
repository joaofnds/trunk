use serde_json::{Value, json};
use trunk_lib::headless::Headless;
use trunk_lib::watcher::WatcherState;

use super::application::boot;
use crate::common::application::invoke;
use crate::common::context::TestContext;

const FILE: &str = "a.txt";

/// A window over a repository where one file gained two lines after `one`.
pub(crate) struct ShownChange {
    ctx: TestContext,
    host: Headless,
}

impl ShownChange {
    pub(crate) fn unstaged() -> Self {
        let ctx = TestContext::builder()
            .with_file(FILE, "one\n")
            .with_commit("Initial commit")
            .build();
        ctx.write(FILE, "one\ntwo\nthree\n");
        let host = boot(WatcherState::disabled());
        invoke(host.caller(), "open_repo", json!({ "path": ctx.path() })).unwrap();

        Self { ctx, host }
    }

    pub(crate) fn staged() -> Self {
        let change = Self::unstaged();
        change.ctx.stage_file(FILE).unwrap();

        change
    }

    pub(crate) fn hunk_in(&self, diff: &str) -> Value {
        let shown = self.call(diff, json!({}));
        let hunk = &shown["hunks"][0];

        json!({ "old_start": hunk["old_start"], "fingerprint": hunk["fingerprint"] })
    }

    pub(crate) fn act_on(&self, hunk: &Value, action: &str) {
        self.call(action, json!({ "hunk": hunk }));
    }

    pub(crate) fn act_on_the_first_line_of(&self, hunk: &Value, action: &str) {
        self.call(action, json!({ "hunk": hunk, "lineIndices": [0] }));
    }

    pub(crate) fn staged_content(&self) -> String {
        self.ctx.staged_content(FILE)
    }

    pub(crate) fn content(&self) -> String {
        std::fs::read_to_string(self.ctx.repo_path().join(FILE)).unwrap()
    }

    /// The view shows no context, so an action that leaves its options out looks for
    /// another hunk and finds none.
    fn call(&self, command: &str, args: Value) -> Value {
        let mut args = args;
        args["path"] = json!(self.ctx.path());
        args["filePath"] = json!(FILE);
        args["options"] = json!({ "contextLines": 0 });

        invoke(self.host.caller(), command, args).unwrap()
    }
}
