use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use trunk_watch::batch::Batch;
use trunk_watch::git_dirs::PathKind;

use crate::watch::{Report, start};

pub(super) fn report_of(kinds: &[PathKind]) -> Report {
    Report::of(&Batch::Paths(
        kinds.iter().map(|&kind| ("path".into(), kind)).collect(),
    ))
}

/// The first `wanted` reports of a watch of `root`, which it is then told to stop.
/// The watch starts past the test's setup writes, so none of them is reported as
/// a change made after it.
pub(super) fn reports_from(root: PathBuf, wanted: usize) -> Receiver<Report> {
    trunk_watch::settled::file_events_settled();
    let (sender, reports) = mpsc::channel();
    let mut left = wanted;
    start(root, move |report| {
        sender.send(report).unwrap();
        left -= 1;
        if left == 0 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .unwrap();

    reports
}
