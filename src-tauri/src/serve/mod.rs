//! `trunk serve`: a repository's commands and events on standard input and output.
//!
//! `trunk serve --port <port>` carries such a session for each connection a window on
//! another machine makes through Tailscale Serve. Both speak the messages in `wire`
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`,
//! `docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

pub mod accounts;
#[cfg(unix)]
mod arrivals;
#[cfg(unix)]
mod door;
mod gate;
pub mod last_exit;
mod lines;
#[cfg(unix)]
mod listen;
mod output;
pub mod refusals;
pub mod secret;
#[cfg(unix)]
mod signals;
pub(crate) mod wire;

use std::cell::LazyCell;
use std::io::{Read, Write};
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::Listener;
use tauri::ipc::{InvokeBody, InvokeResponseBody};

use crate::commands::markdown::resolve_trunk_asset;
use crate::commands::registry;
use crate::events;
use crate::headless::{self, Answer, Headless};
use crate::idle::Idle;
use gate::{Gate, NotAdmitted, Place};
use lines::{Line, Lines};
use output::Output;
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;
use wire::{Refusal, Request};

/// How long a listener's sessions are given to end once it stops listening.
///
/// launchd waits as long for a listener told to stop before it kills it, and a
/// listener whose Trunk was updated waits as long before it starts the new one. A
/// session still running then ends once its command answers, when it finds its
/// viewer gone.
pub const TIME_FOR_SESSIONS: Duration = Duration::from_secs(30);

/// The port of Trunk's Serve mapping, the same on every machine.
pub const SERVE_PORT: u16 = 47801;

/// The bounds a session keeps. The first message states the ones a viewer has to
/// stay inside.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Requests admitted and not yet answered. One more is refused as `busy`.
    pub max_in_flight: usize,
    /// The longest request line, without its newline.
    pub max_request_bytes: usize,
    /// Events that may wait to be written, and as many refusals. A viewer that reads
    /// what the server writes never meets it, so the first message leaves it out.
    pub max_unwritten: usize,
    /// How often the server writes a beat.
    pub beat: Duration,
    /// How long the server hears nothing before it ends.
    pub silence: Duration,
}

impl Limits {
    pub const SHIPPED: Self = Self {
        max_in_flight: 64,
        max_request_bytes: 32 * 1024 * 1024,
        max_unwritten: 256,
        beat: Duration::from_secs(5),
        silence: Duration::from_secs(15),
    };
}

/// When the session began, and the moment each beat after it is due.
pub struct Pace {
    pub started: Instant,
    /// Each item is produced when a beat is due, and is the time it is then.
    pub beats: Box<dyn Iterator<Item = Instant> + Send>,
}

impl Pace {
    /// A beat every `interval` of the machine's clock.
    #[must_use]
    pub fn every(interval: Duration) -> Self {
        Self {
            started: Instant::now(),
            beats: Box::new(std::iter::repeat_with(move || {
                std::thread::sleep(interval);
                Instant::now()
            })),
        }
    }
}

type Boot = Box<dyn FnOnce() -> tauri::Result<Headless> + Send>;
type Start = Box<dyn FnOnce(&Headless) + Send>;

/// The commands a session answers, and the application that runs them, which is
/// built when the first request arrives.
pub struct Application {
    commands: &'static [&'static [&'static str]],
    boot: Boot,
    start: Start,
}

impl Application {
    pub fn new(
        commands: &'static [&'static [&'static str]],
        boot: impl FnOnce() -> tauri::Result<Headless> + Send + 'static,
    ) -> Self {
        Self {
            commands,
            boot: Box::new(boot),
            start: Box::new(|_| {}),
        }
    }

    /// Run `start` on the built application once the session listens for its events,
    /// so the session pushes whatever it emits from its first moment on.
    #[must_use]
    pub fn starting(mut self, start: impl FnOnce(&Headless) + Send + 'static) -> Self {
        self.start = Box::new(start);
        self
    }

    /// Trunk's repository commands and the requests about this machine, with the
    /// services a repository needs beside them.
    #[must_use]
    pub fn repository(environment: Environment) -> Self {
        Self::new(registry::SERVED, move || {
            let backend = crate::backend(
                headless::builder(),
                environment,
                crate::watcher::WatcherState::default(),
                crate::state::TrafficLights::disabled(),
                crate::background_fetch::BackgroundFetch::default(),
                crate::updates::ReleaseSource::default(),
            );

            Headless::boot(backend.invoke_handler(crate::commands::registry::served))
        })
        .starting(|headless| crate::start_repository_services(headless.app()))
    }
}

/// One viewer's stream, served until it ends.
pub struct Session {
    gate: Arc<Gate>,
    failed: Arc<AtomicBool>,
}

impl Session {
    /// Write the first message, then serve `input` on threads of the session's own.
    ///
    /// # Errors
    ///
    /// Returns the system's error when a thread cannot be started.
    pub fn start(
        input: impl Read + Send + 'static,
        output: impl Write + Send + 'static,
        home: &str,
        limits: &Limits,
        pace: Pace,
        application: Application,
    ) -> std::io::Result<Self> {
        let gate = Gate::new(limits.max_in_flight);
        let output = Output::start(output, Arc::clone(&gate), limits.max_unwritten)?;
        let failed = Arc::new(AtomicBool::new(false));
        let heard = Arc::new(AtomicBool::new(false));
        output.opening(wire::hello(home, limits));

        let heartbeat = Heartbeat {
            output: Arc::clone(&output),
            heard: Arc::clone(&heard),
            idle: Idle::new(limits.silence, pace.started),
        };
        std::thread::Builder::new()
            .name("serve-heartbeat".into())
            .spawn(move || heartbeat.run(pace.beats))?;

        let reader = Reader {
            lines: Lines::new(input, limits.max_request_bytes, heard),
            max_request_bytes: limits.max_request_bytes,
            output,
            gate: Arc::clone(&gate),
            failed: Arc::clone(&failed),
            commands: application.commands,
        };
        std::thread::Builder::new()
            .name("serve-reader".into())
            .spawn(move || reader.serve(application.boot, application.start))?;

        Ok(Self { gate, failed })
    }

    /// Take no more requests. The session ends once each one it took is answered.
    pub fn end(&self) {
        self.gate.close();
    }

    /// Wait until the session has ended, and return the process exit code.
    #[must_use]
    pub fn wait(&self) -> i32 {
        self.gate.wait_until_ended();
        i32::from(self.failed.load(Ordering::SeqCst))
    }
}

/// The thread that tells the viewer the link is alive, and ends the session when the
/// viewer has gone silent.
struct Heartbeat {
    output: Arc<Output>,
    /// Set by the reader whenever a byte arrives.
    heard: Arc<AtomicBool>,
    idle: Idle,
}

impl Heartbeat {
    /// What was heard since the last beat is counted as heard now, so the server
    /// ends between one silence limit and one beat more after the last byte.
    fn run(mut self, beats: impl Iterator<Item = Instant>) {
        for now in beats {
            if self.heard.swap(false, Ordering::Relaxed) {
                self.idle.heard(now);
            }
            if self.idle.remaining(now).is_none() {
                self.output.close();
                return;
            }

            self.output.beat();
        }
    }
}

/// The thread that reads the viewer's lines. It hands each command to the
/// application and each answer of its own to the output, and goes back to reading,
/// so it waits for neither a command nor a viewer that reads slowly.
struct Reader<R> {
    lines: Lines<R>,
    max_request_bytes: usize,
    output: Arc<Output>,
    gate: Arc<Gate>,
    failed: Arc<AtomicBool>,
    commands: &'static [&'static [&'static str]],
}

type Built = LazyCell<tauri::Result<Headless>, Boot>;

impl<R: Read> Reader<R> {
    /// The application lives on this thread, which outlives every command it started.
    fn serve(mut self, boot: Boot, start: Start) {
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
                        pending.asset(resolve_trunk_asset(&app, &url));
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
    for name in events::REPOSITORY {
        let output = Arc::clone(output);
        headless.app().listen_any(*name, move |event| {
            output.event(wire::event(name, event.payload()));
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
            Err(error) => self.settle(wire::err(self.id, &json!(error.to_json())), Vec::new()),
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

/// What `trunk serve` was asked to do.
#[cfg(unix)]
#[derive(Debug, PartialEq, Eq)]
enum Mode {
    /// Serve one session on standard input and output.
    Standard,
    /// Listen on the loopback interface at this port.
    Listen(u16),
}

#[cfg(unix)]
impl Mode {
    /// The mode the words after `serve` ask for, or `None` for words that ask for none.
    fn of(arguments: &[String]) -> Option<Self> {
        match arguments {
            [] => Some(Self::Standard),
            [flag, port] if flag == "--port" => port.parse().ok().map(Self::Listen),
            _ => None,
        }
    }
}

/// Serve standard input and output until the session ends, or listen until told to
/// end, and return the process exit code.
#[cfg(unix)]
#[must_use]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub fn run(arguments: &[String], environment: Environment) -> i32 {
    let Some(mode) = Mode::of(arguments) else {
        eprintln!("usage: trunk serve [--port <port>]");
        return 2;
    };
    let context = crate::context::<headless::Runtime>();
    if let Err(refusal) = crate::app_identity::refuse_unknown(&context.config().identifier) {
        eprintln!("{refusal}");
        return 1;
    }
    let Some(home) = environment.text("HOME") else {
        eprintln!("trunk serve: HOME is not set to a path a message can carry");
        return 1;
    };
    if let Mode::Listen(port) = mode {
        let data =
            match trunk_review::reviewdb::data_dir_for(crate::app_identity::RELEASED, &environment)
            {
                Ok(data) => data,
                Err(error) => {
                    eprintln!("trunk serve: {}", error.message);
                    return 1;
                }
            };
        let variable = |name: &str| environment.text(name);
        let Some(tailscale) =
            crate::tailscale::Tailscale::from_environment(variable, std::path::Path::is_file)
        else {
            let reason =
                "Tailscale is not installed on this machine, and TRUNK_TAILSCALE names no client";
            eprintln!("trunk serve: {reason}");
            last_exit::record(&last_exit::within(&data), reason);
            // 0, as for every stop the listener means, so launchd does not start it
            // again every ten seconds until Tailscale is installed.
            return 0;
        };
        let secret = secret::Secret::read(&secret::within(&data));
        if secret.is_none() {
            eprintln!(
                "trunk serve: sharing's secret could not be read, so every request is refused"
            );
        }
        let admission = listen::Admission {
            tailscale,
            deadlines: listen::Deadlines::from_environment(variable),
            directory: std::sync::Arc::new(accounts::Directory::from_environment(variable)),
            sessions_at_once: listen::sessions_at_once(variable),
            secret,
            refusals: std::sync::Arc::new(refusals::Refusals::at(refusals::within(&data))),
        };
        return listen::run(port, admission, &last_exit::within(&data));
    }

    match serve_standard_streams(&home, environment) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("trunk serve: {error}");
            1
        }
    }
}

#[cfg(unix)]
fn serve_standard_streams(home: &str, environment: Environment) -> std::io::Result<i32> {
    let (input, output) = keep_the_wire_from_children()?;
    let signals = signals::Signals::listen()?;
    let session = Arc::new(Session::start(
        input,
        std::io::BufWriter::new(output),
        home,
        &Limits::SHIPPED,
        Pace::every(Limits::SHIPPED.beat),
        Application::repository(environment),
    )?);
    signals.end(Arc::clone(&session));
    let code = session.wait();
    crate::shell_env::wait_for_background();

    Ok(code)
}

/// The viewer's stream, moved to descriptors that close when a child starts. A child
/// that inherits standard input reads `/dev/null`, and what one writes to standard
/// output goes to standard error, so neither a git hook nor a merge driver can take
/// or write a byte of a message.
#[cfg(unix)]
fn keep_the_wire_from_children() -> std::io::Result<(std::fs::File, std::fs::File)> {
    use std::os::fd::{AsFd, AsRawFd};

    let input = std::io::stdin().as_fd().try_clone_to_owned()?;
    let output = std::io::stdout().as_fd().try_clone_to_owned()?;
    let nothing = std::fs::File::open("/dev/null")?;
    replace_descriptor(libc::STDIN_FILENO, nothing.as_raw_fd())?;
    replace_descriptor(libc::STDOUT_FILENO, libc::STDERR_FILENO)?;

    Ok((input.into(), output.into()))
}

#[cfg(unix)]
fn replace_descriptor(replaced: libc::c_int, with: libc::c_int) -> std::io::Result<()> {
    // SAFETY: both are open descriptors of this process, and nothing holds `replaced`
    // as an owned descriptor that would close it twice.
    if unsafe { libc::dup2(with, replaced) } < 0 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}

/// The server ends on a signal, and that is not built for this platform.
#[cfg(not(unix))]
#[must_use]
pub fn run(_arguments: &[String], _environment: Environment) -> i32 {
    eprintln!("trunk serve is not supported on this platform yet");
    1
}
