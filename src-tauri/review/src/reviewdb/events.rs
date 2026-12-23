//! The store's change feed, which a reader blocks on where `poll` asks on a timer.
//!
//! SQLite offers no cross-process hook, and `FSEvents` was measured dropping pure
//! content appends to the WAL, so the writers themselves ring: after every
//! revision-bumping commit, `Store::write` connects once to each socket under
//! `<data_dir>/w/` and hangs up. A subscriber owns one such socket, blocks on
//! `accept`, and then checks `store_meta.revision`, so a coalesced or spurious ring
//! never produces a wrong `Changed`.
//!
//! Unix only: the CLI's watch verb says so on Windows.

mod caller;
mod doorbell;
#[cfg(feature = "test-util")]
mod sync;

pub use doorbell::ring;

use super::schema;
use caller::Caller;
use rusqlite::Connection;
use std::ops::ControlFlow;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use trunk_git::error::{Code, TrunkError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreEvent {
    /// Another connection committed a revision-bumping write.
    Changed { revision: i64 },
    /// The store now refuses this build (a newer Trunk migrated it). Final:
    /// no further events follow.
    Refused,
}

/// A live subscription. Dropping it unbinds the doorbell and removes its
/// socket file.
pub struct StoreEvents {
    receiver: mpsc::Receiver<StoreEvent>,
    stop: Arc<AtomicBool>,
    socket_path: PathBuf,
    thread: Option<std::thread::JoinHandle<()>>,
    /// Rung by [`StoreEvents::sync`] and acknowledged by the listener once it
    /// has finished the ring that carried it.
    #[cfg(feature = "test-util")]
    synced: mpsc::Receiver<()>,
    /// The revision the subscriber has accounted for: read once at subscribe
    /// and advanced by the listener as it announces. Shared with the listener
    /// thread, which is the only writer.
    #[cfg(feature = "test-util")]
    last_revision: Arc<Mutex<Option<i64>>>,
}

impl StoreEvents {
    /// Block until the next event. `None` means the feed ended.
    #[must_use]
    pub fn recv(&self) -> Option<StoreEvent> {
        self.receiver.recv().ok()
    }
}

impl Drop for StoreEvents {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // A self-ring is what unblocks the accept; portable and timer-free.
        let _ = UnixStream::connect(&self.socket_path);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

static SUBSCRIBER_SEQ: AtomicU64 = AtomicU64::new(0);

/// Subscribe to the store under `data_dir`.
///
/// The baseline revision is read after the socket binds, so a commit is either in the
/// baseline already or its ring is queued, and no gap loses an event.
///
/// The socket can be rung from the moment it binds, before anything accepts on it. The
/// kernel queues those connections, so a ring in that window is answered like any
/// later one. That holds only while nothing between the bind and the thread's start
/// connects to the socket or acts on whether something else has.
///
/// # Errors
///
/// Returns `io` when the store will not open or the ring directory cannot be
/// created, and `watch` when the socket will not bind.
pub fn subscribe(data_dir: &Path) -> Result<StoreEvents, TrunkError> {
    let conn = Connection::open(data_dir.join(super::DB_FILE))
        .map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;

    let ring_dir = doorbell::ring_dir(data_dir);
    std::fs::create_dir_all(&ring_dir).map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;
    let socket_path = ring_dir.join(format!(
        "{}-{}.sock",
        std::process::id(),
        SUBSCRIBER_SEQ.fetch_add(1, Ordering::Relaxed),
    ));
    let listener = UnixListener::bind(&socket_path)
        .map_err(|e| TrunkError::new(Code::Watch, e.to_string()))?;

    let last_revision = Arc::new(Mutex::new(super::revision(&conn).ok()));
    #[cfg(feature = "test-util")]
    let baseline = Arc::clone(&last_revision);
    let (sender, receiver) = mpsc::channel();
    #[cfg(feature = "test-util")]
    let (synced_tx, synced) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));

    let listening = Listening {
        conn,
        listener,
        stop: Arc::clone(&stop),
        last_revision,
        events: sender,
        #[cfg(feature = "test-util")]
        synced: synced_tx,
    };
    let thread = std::thread::spawn(move || listening.run());

    Ok(StoreEvents {
        receiver,
        stop,
        socket_path,
        thread: Some(thread),
        #[cfg(feature = "test-util")]
        synced,
        #[cfg(feature = "test-util")]
        last_revision: baseline,
    })
}

/// The listening end of a subscription, which owns its socket and answers it on a
/// thread of its own.
struct Listening {
    conn: Connection,
    listener: UnixListener,
    stop: Arc<AtomicBool>,
    last_revision: Arc<Mutex<Option<i64>>>,
    events: mpsc::Sender<StoreEvent>,
    #[cfg(feature = "test-util")]
    synced: mpsc::Sender<()>,
}

impl Listening {
    fn run(self) {
        while let Ok((mut stream, _)) = self.listener.accept() {
            if self.stop.load(Ordering::Relaxed) {
                return;
            }

            match caller::identify(&mut stream) {
                Caller::Barrier => {
                    #[cfg(feature = "test-util")]
                    let _ = self.synced.send(());
                }
                Caller::Doorbell => {
                    if self.announce_if_moved().is_break() {
                        return;
                    }
                }
            }
        }
    }

    /// Announce a movement of the store's revision exactly once. The feed ends when
    /// the store refuses this build.
    fn announce_if_moved(&self) -> ControlFlow<()> {
        match schema::version_guard(&self.conn) {
            Err(e) if e.code == Code::StoreNewer => {
                let _ = self.events.send(StoreEvent::Refused);
                return ControlFlow::Break(());
            }
            // A transient read failure is not a change and not a refusal; the
            // next ring re-checks.
            Err(_) => return ControlFlow::Continue(()),
            Ok(()) => {}
        }

        let revision = super::revision(&self.conn).ok();
        let previous = std::mem::replace(&mut *self.last_revision.lock().unwrap(), revision);

        if let Some(revision) = revision
            && previous != Some(revision)
        {
            let _ = self.events.send(StoreEvent::Changed { revision });
        }

        ControlFlow::Continue(())
    }
}
