use std::cell::LazyCell;
use std::io::Read;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use tauri::Listener;
use tauri::ipc::{InvokeBody, InvokeResponseBody};
use trunk_git::error::TrunkError;

use super::{Boot, Start};
use crate::asset;
use crate::headless::{Answer, Headless};
use crate::serve::PUSHED_EVENTS;
use crate::serve::gate::{Gate, NotAdmitted, Place};
use crate::serve::lines::{Line, Lines};
use crate::serve::output::Output;
use crate::serve::wire::{self, Refusal, Request};

/// The thread that reads the viewer's lines. It hands each command to the
/// application and each answer of its own to the output, and goes back to reading,
/// so it waits for neither a command nor a viewer that reads slowly.
pub(super) struct Reader<R> {
    pub(super) lines: Lines<R>,
    pub(super) max_request_bytes: usize,
    pub(super) output: Arc<Output>,
    pub(super) gate: Arc<Gate>,
    pub(super) failed: Arc<AtomicBool>,
    pub(super) commands: &'static [&'static [&'static str]],
}

type Built = LazyCell<tauri::Result<Headless>, Boot>;

impl<R: Read> Reader<R> {
    /// The application lives on this thread, which outlives every command it started.
    pub(super) fn serve(mut self, boot: Boot, start: Start) {
        let output = Arc::clone(&self.output);
        let application: Built = LazyCell::new(Box::new(move || {
            let headless = boot()?;
            push_repository_events(&headless, &output);
            start(&headless);
            Ok(headless)
        }));
        let _ends_the_session_before_the_application_goes = Ending {
            gate: Arc::clone(&self.gate),
            output: Arc::clone(&self.output),
            failed: Arc::clone(&self.failed),
        };

        while let Some(line) = self.lines.next() {
            if self.take(line, &application).is_break() {
                break;
            }
        }
    }

    /// Answer one line, or break when the server cannot go on.
    fn take(&self, line: Line, application: &Built) -> ControlFlow<()> {
        let Line::Whole(line) = line else {
            let limit = self.max_request_bytes;
            self.refuse(None, &Refusal::Oversized { limit });
            return ControlFlow::Continue(());
        };

        match Request::parse(&line) {
            Ok(Request::Beat) => self.output.beat(),
            Ok(Request::Command { id, name, .. })
                if !self.commands.iter().any(|set| set.contains(&name.as_str())) =>
            {
                self.refuse(Some(id), &Refusal::UnknownCommand(&name));
            }
            Ok(Request::Command {
                id,
                name,
                arguments,
            }) => {
                return self.start(application, id, |headless, pending| {
                    let arguments = InvokeBody::Json(Value::Object(arguments));
                    headless
                        .caller()
                        .invoke(&name, arguments, move |answer| pending.answer(answer));
                });
            }
            Ok(Request::Asset { id, url }) => {
                return self.start(application, id, |headless, pending| {
                    let app = headless.app().handle().clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        pending.asset(asset::read(&app, &url));
                    });
                });
            }
            Err(malformed) => self.refuse(malformed.id, &Refusal::Malformed(malformed.reason)),
        }
        ControlFlow::Continue(())
    }

    /// Give the request `id` a place and start its `work`, which answers it from
    /// another thread. Break when there is no application to do the work.
    fn start(
        &self,
        application: &Built,
        id: u64,
        work: impl FnOnce(&Headless, Pending),
    ) -> ControlFlow<()> {
        let Some(pending) = self.admit(id) else {
            return ControlFlow::Continue(());
        };
        let headless = match &**application {
            Ok(headless) => headless,
            Err(error) => {
                eprintln!("trunk serve: the application could not be built: {error}");
                pending.refuse(&Refusal::Unavailable);
                self.failed.store(true, Ordering::SeqCst);
                return ControlFlow::Break(());
            }
        };

        work(headless, pending);
        ControlFlow::Continue(())
    }

    /// A place for the request `id`, or `None` once it has been refused one.
    fn admit(&self, id: u64) -> Option<Pending> {
        match self.gate.admit() {
            Ok(place) => Some(Pending {
                id,
                place: Some(place),
                output: Arc::clone(&self.output),
            }),
            Err(NotAdmitted::Full) => {
                let bound = self.gate.bound();
                self.refuse(Some(id), &Refusal::Busy { bound });
                None
            }
            Err(NotAdmitted::Closed) => {
                self.refuse(Some(id), &Refusal::Ending);
                None
            }
        }
    }

    fn refuse(&self, id: Option<u64>, refusal: &Refusal) {
        self.output.refusal(wire::refused(id, refusal));
    }
}

/// What the reading thread does as it ends, whatever ended it: take no more requests,
/// wait for each one taken to be answered, and close the output. A reading thread that
/// panicked fails the session.
struct Ending {
    gate: Arc<Gate>,
    output: Arc<Output>,
    failed: Arc<AtomicBool>,
}

impl Drop for Ending {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.failed.store(true, Ordering::SeqCst);
        }

        self.gate.close();
        self.gate.wait_until_ended();
        self.output.close();
    }
}

/// Write each repository event the application emits. Nothing subscribes to an app
/// event, so none can leave the server.
fn push_repository_events(headless: &Headless, output: &Arc<Output>) {
    for name in PUSHED_EVENTS {
        let output = Arc::clone(output);
        headless.app().listen_any(name, move |event| {
            output.event(wire::event(wire::Event {
                name,
                payload: event.payload(),
            }));
        });
    }
}

/// A request a command is running for. Dropped unanswered, which is what a command
/// that panics does to it, it answers with a refusal.
struct Pending {
    id: u64,
    place: Option<Place>,
    output: Arc<Output>,
}

impl Pending {
    fn answer(mut self, answer: Answer) {
        match answer {
            Ok(InvokeResponseBody::Json(json)) => self.settle(wire::ok(self.id, &json), Vec::new()),
            Ok(InvokeResponseBody::Raw(bytes)) => self.settle(
                wire::raw(self.id, bytes.len(), "application/octet-stream"),
                bytes,
            ),
            Err(error) => self.settle(wire::err(self.id, &error), Vec::new()),
        }
    }

    fn asset(mut self, read: Result<(Vec<u8>, &'static str), TrunkError>) {
        match read {
            Ok((bytes, mime)) => self.settle(wire::raw(self.id, bytes.len(), mime), bytes),
            Err(error) => self.settle(wire::err(self.id, &json!(error)), Vec::new()),
        }
    }

    fn refuse(mut self, refusal: &Refusal) {
        self.settle(wire::refused(Some(self.id), refusal), Vec::new());
    }

    /// Hand over the request's one reply.
    fn settle(&mut self, line: String, bytes: Vec<u8>) {
        if let Some(place) = self.place.take() {
            self.output.reply(place, line, bytes);
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if self.place.is_some() {
            self.settle(wire::refused(Some(self.id), &Refusal::Panicked), Vec::new());
        }
    }
}
