//! The server's output. One thread writes it, and every other thread hands that
//! thread what to write, so none of them waits on a viewer that reads slowly.

use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use super::gate::{Gate, Owed, Place};
use super::wire;

pub(super) struct Output {
    queue: Mutex<Queue>,
    changed: Condvar,
    gate: Arc<Gate>,
    /// How many events may wait to be written, and how many refusals.
    bound: usize,
}

struct Queue {
    waiting: VecDeque<Message>,
    events: usize,
    refusals: usize,
    beat_due: bool,
    open: bool,
}

struct Message {
    line: String,
    bytes: Vec<u8>,
    kind: Kind,
}

enum Kind {
    Opening(Owed),
    Reply { place: Place, owed: Owed },
    Refusal(Owed),
    Event,
    Beat,
}

impl Message {
    fn write(self, sink: &mut impl Write) -> std::io::Result<()> {
        let _owed_until_flushed = match self.kind {
            Kind::Reply { place, owed } => {
                drop(place);
                Some(owed)
            }
            Kind::Opening(owed) | Kind::Refusal(owed) => Some(owed),
            Kind::Event | Kind::Beat => None,
        };

        sink.write_all(self.line.as_bytes())?;
        sink.write_all(b"\n")?;
        sink.write_all(&self.bytes)?;
        sink.flush()
    }
}

impl Output {
    /// Start the thread that writes `sink`. `bound` events may wait to be written,
    /// and as many refusals.
    ///
    /// # Errors
    ///
    /// Returns the system's error when the thread cannot be started.
    pub(super) fn start(
        sink: impl Write + Send + 'static,
        gate: Arc<Gate>,
        bound: usize,
    ) -> std::io::Result<Arc<Self>> {
        let output = Arc::new(Self {
            queue: Mutex::new(Queue {
                waiting: VecDeque::new(),
                events: 0,
                refusals: 0,
                beat_due: false,
                open: true,
            }),
            changed: Condvar::new(),
            gate,
            bound,
        });
        let written = Arc::clone(&output);
        std::thread::Builder::new()
            .name("serve-writer".into())
            .spawn(move || written.write_until_closed(sink))?;

        Ok(output)
    }

    /// Hand over a line of the opening, which is owed like a reply.
    pub(super) fn opening(&self, line: String) {
        let owed = self.gate.owe();
        let mut queue = self.queue();
        if queue.open {
            queue.waiting.push_back(Message {
                line,
                bytes: Vec::new(),
                kind: Kind::Opening(owed),
            });
        }
        drop(queue);

        self.changed.notify_all();
    }

    /// Hand over the reply to the request that holds `place`: `line`, then the raw
    /// bytes it names. It never waits, since the bound on requests in flight is
    /// also the bound on replies that wait here.
    pub(super) fn reply(&self, mut place: Place, line: String, bytes: Vec<u8>) {
        let owed = self.gate.owe();
        place.finished();
        let mut queue = self.queue();
        if queue.open {
            queue.waiting.push_back(Message {
                line,
                bytes,
                kind: Kind::Reply { place, owed },
            });
        }
        drop(queue);

        self.changed.notify_all();
    }

    /// Hand over a refusal without waiting, so the thread that reads the viewer
    /// goes on reading. A viewer that has left as many refusals unread as the bound
    /// allows is not reading, and one more closes the output.
    pub(super) fn refusal(&self, line: String) {
        let owed = self.gate.owe();
        let mut queue = self.queue();
        if !queue.open {
            return;
        }

        if queue.refusals == self.bound {
            drop(queue);
            eprintln!(
                "trunk serve: {} refusals wait for a viewer that reads none of them",
                self.bound
            );
            self.close();
            return;
        }

        queue.refusals += 1;
        queue.waiting.push_back(Message {
            line,
            bytes: Vec::new(),
            kind: Kind::Refusal(owed),
        });
        drop(queue);

        self.changed.notify_all();
    }

    /// Hand over an event, waiting while as many events as the bound allows are
    /// unwritten. Closing the output ends the wait.
    pub(super) fn event(&self, line: String) {
        let mut queue = self
            .changed
            .wait_while(self.queue(), |queue| {
                queue.open && queue.events == self.bound
            })
            .expect("no thread panics while it holds the queue");
        if !queue.open {
            return;
        }

        queue.events += 1;
        queue.waiting.push_back(Message {
            line,
            bytes: Vec::new(),
            kind: Kind::Event,
        });
        drop(queue);

        self.changed.notify_all();
    }

    /// Have a beat written next. Beats that fall due before one is written are
    /// written as that one.
    pub(super) fn beat(&self) {
        self.queue().beat_due = true;
        self.changed.notify_all();
    }

    /// Drop what waits to be written and every later message, let go of each
    /// thread waiting to hand one over, and end the server once no command is
    /// running. It returns while the writer is stuck in a write, and the writer
    /// lets go of the sink when that write returns.
    pub(super) fn close(&self) {
        let unwritten = {
            let mut queue = self.queue();
            queue.open = false;
            std::mem::take(&mut queue.waiting)
        };
        self.gate.abandon();
        self.gate.close();
        drop(unwritten);

        self.changed.notify_all();
    }

    fn write_until_closed(&self, mut sink: impl Write) {
        while let Some(message) = self.next() {
            if let Err(error) = message.write(&mut sink) {
                eprintln!("trunk serve: the output could not be written: {error}");
                self.close();
            }
        }
    }

    /// The next message to write, once there is one, or `None` once the output is
    /// closed.
    fn next(&self) -> Option<Message> {
        let mut queue = self
            .changed
            .wait_while(self.queue(), |queue| {
                queue.open && !queue.beat_due && queue.waiting.is_empty()
            })
            .expect("no thread panics while it holds the queue");
        if !queue.open {
            return None;
        }

        let next = queue.take_next();
        drop(queue);
        self.changed.notify_all();

        Some(next)
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue
            .lock()
            .expect("no thread panics while it holds the queue")
    }
}

impl Queue {
    /// A beat that is due goes first, so a long queue does not delay the sign that
    /// the link is alive.
    fn take_next(&mut self) -> Message {
        if self.beat_due {
            self.beat_due = false;
            return Message {
                line: wire::BEAT.into(),
                bytes: Vec::new(),
                kind: Kind::Beat,
            };
        }

        let next = self
            .waiting
            .pop_front()
            .expect("the writer was woken for a message");
        match next.kind {
            Kind::Event => self.events -= 1,
            Kind::Refusal(_) => self.refusals -= 1,
            Kind::Opening(_) | Kind::Reply { .. } | Kind::Beat => {}
        }

        next
    }
}
