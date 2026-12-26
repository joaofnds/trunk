use std::path::Path;
use trunk_lib::cli::review::output::Format;
use trunk_lib::cli::review::watch;
use trunk_review::reviewdb;

use crate::cli::fixtures::binary::review_cli;
use crate::cli::fixtures::store::{published_thread_id, repo_with_one_file, seed_reviews};
use crate::cli::fixtures::watch_output::WatchOutput;
use crate::common::context::TestContext;
use crate::common::waiting::DEADLINE;

/// Watches on a thread that nothing ends but the test's process, since a watch waits
/// for the next change for as long as it can be written to.
fn watch_on_a_thread(ctx: &TestContext, canonical: &Path) -> WatchOutput {
    let (reader, mut writer) = std::io::pipe().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let canonical = canonical.to_path_buf();
    std::thread::spawn(move || watch::watch(&store, &canonical, Format::Text, &mut writer));

    let printed = WatchOutput::of(reader);
    printed.says_it_is_watching();
    printed
}

#[test]
fn watch_can_be_driven_to_completion_through_its_sink_with_no_process() {
    let ctx = repo_with_one_file();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let printed = watch_on_a_thread(&ctx, &canonical);

    review_cli(&ctx, &["reply", thread_id.as_str(), "waking the watcher"]);

    assert_eq!(
        printed.next_line().as_deref(),
        Some(published.as_str()),
        "the changed review's id, one line, nothing else",
    );
}

#[test]
fn watch_ends_at_the_first_change_nobody_is_left_to_read() {
    let ctx = repo_with_one_file();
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

    review_cli(&ctx, &["reply", thread_id.as_str(), "is anyone there"]);

    assert_eq!(
        outcome.recv_timeout(DEADLINE),
        Ok(Err(trunk_git::error::Code::IoError)),
    );
}
