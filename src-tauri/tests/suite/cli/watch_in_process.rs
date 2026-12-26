mod watches;

use std::io::{BufRead, BufReader};

use trunk_git::error::Code;
use trunk_git::test_repo::DEADLINE;

use crate::cli::fixtures::reviewed::Reviewed;
use crate::cli::fixtures::watch_output::WatchOutput;
use watches::watch_into;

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
