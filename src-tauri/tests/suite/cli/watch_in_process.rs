use std::io::{BufRead, BufReader, PipeWriter};
use std::sync::mpsc::{Receiver, channel};

use trunk_git::error::Code;
use trunk_git::test_repo::DEADLINE;
use trunk_lib::cli::review::output::Format;
use trunk_lib::cli::review::watch;
use trunk_review::reviewdb;

use crate::cli::fixtures::reviewed::Reviewed;
use crate::cli::fixtures::watch_output::WatchOutput;

/// Watches on a thread that nothing ends but the test's process, since a watch waits
/// for the next change for as long as it can be written to.
fn watch_into(mut writer: PipeWriter, repo: &Reviewed) -> Receiver<Result<(), Code>> {
    let store = reviewdb::open(repo.ctx.data_dir()).unwrap();
    let canonical = repo.canonical.clone();
    let (ended, outcome) = channel();
    std::thread::spawn(move || {
        let watched = watch::watch(&store, &canonical, Format::Text, &mut writer);
        ended.send(watched.map_err(|error| error.code)).unwrap();
    });

    outcome
}

#[test]
fn a_watch_needs_no_process_of_its_own() {
    let repo = Reviewed::new();
    let (reader, writer) = std::io::pipe().unwrap();
    let _outcome = watch_into(writer, &repo);
    let printed = WatchOutput::of(reader);
    printed.says_it_is_watching();

    repo.printed_by(&["reply", repo.note.as_str(), "waking the watcher"]);

    assert_eq!(printed.next_line(), Some(repo.sent.to_string()));
}

#[test]
fn a_watch_ends_at_the_first_change_nobody_is_left_to_read() {
    let repo = Reviewed::new();
    let (reader, writer) = std::io::pipe().unwrap();
    let outcome = watch_into(writer, &repo);
    let mut reader = BufReader::new(reader);
    reader.read_line(&mut String::new()).unwrap();
    drop(reader);

    repo.printed_by(&["reply", repo.note.as_str(), "is anyone there"]);

    assert_eq!(outcome.recv_timeout(DEADLINE), Ok(Err(Code::IoError)));
}
