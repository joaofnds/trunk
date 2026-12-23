use std::path::Path;
use std::time::Duration;
use trunk_lib::cli::review::output::Format;
use trunk_lib::cli::review::watch;
use trunk_review::reviewdb;

use crate::common::context::TestContext;
use crate::fixtures::binary::trunk_review_in;
use crate::fixtures::store::{published_thread_id, seed_reviews};

/// `watch` driven straight through `run`'s sink on a background thread, with
/// no child process.
struct WatchThread {
    lines: std::sync::mpsc::Receiver<String>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl WatchThread {
    fn spawn(ctx: &TestContext, canonical: &Path, format: Format) -> Self {
        let (reader, mut writer) = std::io::pipe().unwrap();
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let canonical = canonical.to_path_buf();

        let handle = std::thread::spawn(move || {
            let _ = watch::watch(&store, &canonical, format, &mut writer);
        });

        let (sender, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(reader).lines() {
                let Ok(line) = line else { return };
                if sender.send(line).is_err() {
                    return;
                }
            }
        });

        let watch = Self {
            lines,
            handle: Some(handle),
        };
        assert!(
            watch
                .next_line(Duration::from_secs(10))
                .is_some_and(|l| l.starts_with("# watching")),
            "the readiness line must come first",
        );
        watch
    }

    fn next_line(&self, timeout: Duration) -> Option<String> {
        self.lines.recv_timeout(timeout).ok()
    }
}

impl Drop for WatchThread {
    fn drop(&mut self) {
        // `watch` blocks on `recv()` forever absent a `Refused` event, so the
        // thread is intentionally left running rather than joined: the
        // process exit reclaims it, exactly as the built-binary tests reclaim
        // `WatchChild` by killing it rather than waiting for a normal exit.
        self.handle.take();
    }
}

#[test]
fn watch_can_be_driven_to_completion_through_its_sink_with_no_process() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let watch = WatchThread::spawn(&ctx, &canonical, Format::Text);

    trunk_review_in(
        ctx.repo_path(),
        &["reply", &thread_id, "waking the watcher"],
        ctx.data_dir(),
    );

    assert_eq!(
        watch.next_line(Duration::from_secs(10)).as_deref(),
        Some(published.as_str()),
        "the changed review's id, one line, nothing else",
    );
}

#[test]
fn watch_ends_at_the_first_change_nobody_is_left_to_read() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let (reader, mut writer) = std::io::pipe().unwrap();
    let (ended, outcome) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let watched = watch::watch(&store, &canonical, Format::Text, &mut writer);
        ended.send(watched.map_err(|error| error.code)).unwrap();
    });
    let mut reader = std::io::BufReader::new(reader);
    std::io::BufRead::read_line(&mut reader, &mut String::new()).unwrap();
    drop(reader);

    trunk_review_in(
        ctx.repo_path(),
        &["reply", &thread_id, "is anyone there"],
        ctx.data_dir(),
    );

    assert_eq!(
        outcome.recv_timeout(Duration::from_secs(10)),
        Ok(Err(trunk_git::error::Code::Io)),
    );
}
