use std::convert::Infallible;
use std::sync::mpsc;
use std::time::Duration;

use crate::machines::deadline::{Heard, Listened, Quiet, listen_by_the_clock};

pub(super) fn after(heard: &[bool]) -> Vec<bool> {
    let mut quiet = Quiet::default();

    heard
        .iter()
        .map(|&heard| quiet.must_cut_after_a_beat(heard))
        .collect()
}

pub(super) fn listened_by_the_clock(over: mpsc::Receiver<Infallible>) -> mpsc::Receiver<()> {
    let (was_cut, cut) = mpsc::channel();

    listen_by_the_clock(Listened {
        beat: Duration::from_millis(1),
        heard: Heard::default(),
        cut: Box::new(move || was_cut.send(()).unwrap()),
        over,
    });

    cut
}
