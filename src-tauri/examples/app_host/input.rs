//! The host's standard input: which lines the application answers, which the reading
//! thread answers itself, and what the input ending means.

use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::common::deadlines::Deadlines;
use crate::protocol::{Output, Request, reply_line};

/// How many of the requests handed to the application it has not answered yet. One
/// counts as answered from just before its answer is written, so whoever has read
/// every answer finds none here.
#[derive(Clone, Default)]
pub(crate) struct Unanswered(Arc<AtomicUsize>);

impl Unanswered {
    fn one_more(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    pub(crate) fn one_fewer(&self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }

    fn more_than_one(&self) -> bool {
        self.0.load(Ordering::SeqCst) > 1
    }
}

/// Each line read from standard input that asks something of the application, in
/// the order read. A line that is an `Aside` is answered by the thread that reads
/// them and never handed on. Input that ends before a request to shut down ends
/// the host where it stands, since the application may be at a request it never
/// answers, and whatever read the answers has gone. So does input that ends after
/// one while another request is `unanswered`. With that request alone unanswered,
/// the application shuts down in order.
pub(crate) fn requests(
    output: &Output,
    connecting: &Deadlines,
    unanswered: &Unanswered,
) -> std::sync::mpsc::Receiver<String> {
    let (read, lines) = std::sync::mpsc::channel();
    let (output, connecting, unanswered) = (output.clone(), connecting.clone(), unanswered.clone());

    std::thread::spawn(move || {
        let mut asked_to_shut_down = false;

        for line in std::io::stdin().lock().lines() {
            let line =
                line.unwrap_or_else(|e| end_where_it_stands(&format!("read its input: {e}")));
            if let Ok(aside) = serde_json::from_str::<Aside>(&line) {
                output.send(&aside.answered(&connecting));
                continue;
            }

            if asks_to_shut_down(&line) {
                asked_to_shut_down = true;
            }
            unanswered.one_more();
            if read.send(line).is_err() {
                return;
            }
        }

        if !asked_to_shut_down {
            end_where_it_stands("its input ended before it was asked to shut down");
        }
        if unanswered.more_than_one() {
            end_where_it_stands(
                "its input ended with a request before the one to shut down unanswered",
            );
        }
    });

    lines
}

fn asks_to_shut_down(line: &str) -> bool {
    matches!(serde_json::from_str(line), Ok(Request::Shutdown { .. }))
}

fn end_where_it_stands(why: &str) -> ! {
    eprintln!("app_host: {why}");
    std::process::exit(1)
}

/// A request answered by the thread that reads it, while the application may
/// still be at an earlier one.
#[derive(Deserialize)]
#[serde(tag = "verb", rename_all = "camelCase")]
enum Aside {
    /// Every try at connecting to another machine being made now has gone on for
    /// longer than goes unsaid. A command that waits for such a try is unanswered
    /// until this arrives or the try is over, and requests are served one at a
    /// time.
    ConnectGracePasses { id: u64 },
    /// The time a try at connecting to another machine may take runs out, for
    /// every try being made now, each of which runs out of grace first when it
    /// had not. The command that waits for such a try is unanswered until this
    /// arrives, and requests are served one at a time.
    ConnectDeadlinePasses { id: u64 },
    /// Every link to another machine made now has carried nothing for as long as
    /// a link may, and is cut, which a link otherwise is by the clock.
    LinkSilenceRunsOut { id: u64 },
}

impl Aside {
    /// What the thread that reads the request answers it with: how many tries
    /// `connecting` told.
    fn answered(&self, connecting: &Deadlines) -> Value {
        let (id, told) = match self {
            Self::ConnectGracePasses { id } => (*id, connecting.grace_passes()),
            Self::ConnectDeadlinePasses { id } => (*id, connecting.pass()),
            Self::LinkSilenceRunsOut { id } => (*id, connecting.silence_passes()),
        };

        reply_line(id, Ok(Ok(json!(told))))
    }
}
