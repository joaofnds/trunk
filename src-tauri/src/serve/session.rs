mod reader;

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::gate::Gate;
use super::lines::Lines;
use super::output::Output;
use super::wire;
use crate::headless::Headless;
use crate::idle::Idle;
use reader::Reader;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_in_flight: usize,
    pub max_request_bytes: usize,
    /// A viewer that reads what the server writes never meets this bound, so the first
    /// message leaves it out.
    pub max_unwritten: usize,
    pub beat: Duration,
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

pub struct Pace {
    pub started: Instant,
    /// Each item is produced when a beat is due, and is the time it is then.
    pub beats: Box<dyn Iterator<Item = Instant> + Send>,
}

#[cfg(unix)]
impl Pace {
    #[must_use]
    #[expect(
        clippy::disallowed_methods,
        reason = "this is the real clock and the real wait"
    )]
    pub(crate) fn every(interval: Duration) -> Self {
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

    /// Runs once the session listens for the application's events, so the session
    /// pushes whatever it emits from its first moment on.
    #[must_use]
    pub fn starting(mut self, start: impl FnOnce(&Headless) + Send + 'static) -> Self {
        self.start = Box::new(start);
        self
    }
}

pub struct Session {
    gate: Arc<Gate>,
    failed: Arc<AtomicBool>,
}

impl Session {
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

    /// The session ends once each request it took is answered.
    #[cfg(unix)]
    pub(crate) fn end(&self) {
        self.gate.close();
    }

    #[must_use]
    pub fn wait(&self) -> i32 {
        self.gate.wait_until_ended();
        i32::from(self.failed.load(Ordering::SeqCst))
    }
}

struct Heartbeat {
    output: Arc<Output>,
    heard: Arc<AtomicBool>,
    idle: Idle,
}

impl Heartbeat {
    /// What was heard since the last beat is counted as heard now, so the server ends
    /// between one silence limit and one beat more after the last byte.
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
