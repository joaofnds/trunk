//! One viewer's session: what it takes, what it answers, and when it ends.

mod reader;

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use trunk_git::environment::Environment;

use super::gate::Gate;
use super::lines::Lines;
use super::output::Output;
use super::wire;
use crate::application::{Backend, start_repository_services};
use crate::background_fetch::BackgroundFetch;
use crate::commands::registry;
use crate::headless::{self, Headless};
use crate::idle::Idle;
use crate::traffic_lights::TrafficLights;
use crate::updates::ReleaseSource;
use crate::watcher::WatcherState;
use reader::Reader;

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
            let backend = Backend {
                environment,
                watcher: WatcherState::default(),
                traffic_lights: TrafficLights::disabled(),
                background_fetch: BackgroundFetch::default(),
                releases: ReleaseSource::default(),
            };

            Headless::boot(
                backend
                    .manage_on(headless::builder())
                    .invoke_handler(crate::commands::registry::served),
            )
        })
        .starting(|headless| start_repository_services(headless.app()))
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
