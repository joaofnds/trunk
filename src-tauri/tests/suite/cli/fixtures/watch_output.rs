use std::io::{BufRead, BufReader, Read};
use std::sync::mpsc::{Receiver, channel};

use crate::common::waiting::DEADLINE;

pub(crate) struct WatchOutput(Receiver<String>);

impl WatchOutput {
    pub(crate) fn of(printed: impl Read + Send + 'static) -> Self {
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(printed).lines() {
                let Ok(line) = line else { return };

                if sender.send(line).is_err() {
                    return;
                }
            }
        });

        Self(lines)
    }

    pub(crate) fn says_it_is_watching(&self) {
        assert!(
            self.next_line()
                .is_some_and(|line| line.starts_with("# watching")),
            "the readiness line must come first",
        );
    }

    pub(crate) fn next_line(&self) -> Option<String> {
        self.0.recv_timeout(DEADLINE).ok()
    }
}
