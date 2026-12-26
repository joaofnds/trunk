use std::io::PipeWriter;
use std::sync::mpsc::{Receiver, channel};

use trunk_git::error::Code;
use trunk_lib::cli::review::output::Format;
use trunk_lib::cli::review::watch;
use trunk_review::reviewdb;

use crate::cli::fixtures::reviewed::Reviewed;

/// Watches on a thread that nothing ends but the test's process, since a watch waits
/// for the next change for as long as it can be written to.
pub(super) fn watch_into(mut writer: PipeWriter, repo: &Reviewed) -> Receiver<Result<(), Code>> {
    let store = reviewdb::open(repo.ctx.data_dir()).unwrap();
    let canonical = repo.canonical.clone();
    let (ended, outcome) = channel();
    std::thread::spawn(move || {
        let watched = watch::watch(&store, &canonical, Format::Text, &mut writer);
        ended.send(watched.map_err(|error| error.code)).unwrap();
    });

    outcome
}
