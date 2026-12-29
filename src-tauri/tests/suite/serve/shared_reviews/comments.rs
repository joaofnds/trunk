use serde_json::{Value, json};

use crate::common::context::TestContext;
use crate::common::serve::harness::ServeHarness;
use crate::common::serve::viewer::Viewer;
use crate::serve::fixtures::answers::{head, strings};

pub(super) fn comment(viewer: &mut Viewer, repository: &TestContext, text: &str) {
    let anchor = json!({
        "commit_oid": head(repository),
        "file_path": "notes.md",
        "source": "Diff",
        "side": "New",
        "start_line": 1,
        "end_line": 1,
    });
    viewer.call(
        "add_thread",
        json!({
            "path": repository.path(),
            "text": text,
            "anchor": anchor,
            "cachedExcerpt": "notes",
            "delivery": "send",
            "wholeFile": false,
        }),
    );
}

pub(super) fn threads_shown_by(viewer: &mut Viewer, repository: &TestContext) -> Value {
    let reviews = viewer.call("read_reviews", json!({ "path": repository.path() }));

    reviews["active"]["threads"].clone()
}

pub(super) fn a_sent_comment(harness: &ServeHarness, repository: &TestContext) -> String {
    let (mut server, mut viewer) = harness.serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    comment(
        &mut viewer,
        repository,
        "why notes and not a README section?",
    );
    let threads = threads_shown_by(&mut viewer, repository);
    viewer.close();
    server.exit();

    threads[0]["id"].as_str().unwrap().to_owned()
}

pub(super) fn sorted_texts(threads: &Value) -> Vec<&str> {
    let mut texts = strings(threads, "text");
    texts.sort_unstable();

    texts
}
