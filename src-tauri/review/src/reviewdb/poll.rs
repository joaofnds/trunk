//! Announces what another process commits to the store, a CLI reply or a second app.
//!
//! `PRAGMA data_version` moves when any other connection commits and never for this
//! connection's own work. `store_meta.revision` then says whether the commit is worth
//! announcing, since the draft autosave commits without raising it.
//!
//! The connection must stay in autocommit: a read transaction held open under WAL freezes
//! its snapshot, and `data_version` stops moving.

use super::{DB_FILE, revision, schema, sqlite_error};
use rusqlite::Connection;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;
use trunk_git::error::TrunkError;

#[cfg(any(test, feature = "test-util"))]
mod manual_ticker;
#[cfg(any(test, feature = "test-util"))]
pub use manual_ticker::{ManualTicker, PollDriver};

const INTERVAL: Duration = Duration::from_millis(300);

/// Watch the store under `data_dir`, calling `on_change` when another connection
/// committed a revision-bumping write.
///
/// Only movement after the baseline is announced, and the baseline is read before this
/// function returns: a write the caller makes after `spawn` is always seen. Reading it
/// on the spawned thread instead would lose any write that landed before that thread
/// was first scheduled.
pub fn spawn(data_dir: &Path, on_change: impl Fn() + Send + 'static) -> PollHandle {
    let stop = Arc::new(AtomicBool::new(false));
    let ticker = ClockTicker {
        stop: Arc::clone(&stop),
    };

    PollHandle {
        stop,
        thread: start(data_dir, ticker, on_change),
        joins_on_drop: true,
    }
}

/// [`spawn`], with each cycle released by the ticker's [`PollDriver`].
#[cfg(any(test, feature = "test-util"))]
pub fn spawn_ticked(
    data_dir: &Path,
    ticker: ManualTicker,
    on_change: impl Fn() + Send + 'static,
) -> PollHandle {
    PollHandle {
        stop: Arc::new(AtomicBool::new(false)),
        thread: start(data_dir, ticker, on_change),
        joins_on_drop: false,
    }
}

/// Stops the loop when dropped. The loop also ends by itself once a newer build has
/// migrated the store.
pub struct PollHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// A clock-paced loop wakes on its own and can be joined. A ticked loop waits until
    /// its driver ticks or hangs up, so joining it would never return.
    joins_on_drop: bool,
}

impl PollHandle {
    /// Whether a loop was started and has since ended, which waits for it to end.
    #[cfg(any(test, feature = "test-util"))]
    #[must_use]
    pub fn ran_and_stopped(mut self) -> bool {
        self.thread
            .take()
            .is_some_and(|thread| thread.join().is_ok())
    }
}

impl Drop for PollHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);

        if let Some(thread) = self.thread.take()
            && self.joins_on_drop
        {
            let _ = thread.join();
        }
    }
}

/// Paces the poll loop, and is told what the loop has done.
trait Ticker: Send + 'static {
    /// Blocks until the next cycle is due, and answers `false` when the loop should end.
    fn wait(&self) -> bool;

    /// Called on the thread that read the baseline, right after it did.
    fn baseline_read(&self) {}

    fn cycle_done(&self) {}
}

struct ClockTicker {
    stop: Arc<AtomicBool>,
}

impl Ticker for ClockTicker {
    #[expect(clippy::disallowed_methods, reason = "this is the real wait")]
    fn wait(&self) -> bool {
        std::thread::sleep(INTERVAL);
        !self.stop.load(Ordering::Relaxed)
    }
}

fn start(
    data_dir: &Path,
    ticker: impl Ticker,
    on_change: impl Fn() + Send + 'static,
) -> Option<JoinHandle<()>> {
    let conn = match connect(data_dir) {
        Ok(conn) => conn,
        Err(error) => {
            eprintln!("review poll: cannot open {}: {error}", data_dir.display());
            return None;
        }
    };
    let baseline = Seen::baseline(&conn);
    ticker.baseline_read();

    Some(std::thread::spawn(move || {
        run(&conn, baseline, &ticker, on_change);
    }))
}

fn connect(data_dir: &Path) -> Result<Connection, TrunkError> {
    std::fs::create_dir_all(data_dir)?;
    Connection::open(data_dir.join(DB_FILE)).map_err(sqlite_error)
}

fn run(conn: &Connection, mut seen: Seen, ticker: &impl Ticker, on_change: impl Fn()) {
    while ticker.wait() {
        match seen.look_again(conn) {
            Ok(ControlFlow::Break(())) => return,
            Ok(ControlFlow::Continue(Moved::Revision)) => on_change(),
            Ok(ControlFlow::Continue(Moved::Nothing)) | Err(_) => {}
        }

        ticker.cycle_done();
    }
}

/// What the store held at the last look.
struct Seen {
    data_version: i64,
    revision: i64,
}

enum Moved {
    Revision,
    Nothing,
}

impl Seen {
    fn baseline(conn: &Connection) -> Self {
        Self {
            data_version: data_version(conn).unwrap_or(0),
            revision: revision_or_start(conn),
        }
    }

    /// Breaks once a newer build has migrated the store, which every later look would
    /// only refuse again.
    fn look_again(&mut self, conn: &Connection) -> Result<ControlFlow<(), Moved>, TrunkError> {
        if schema::user_version(conn)? > schema::CURRENT_VERSION {
            return Ok(ControlFlow::Break(()));
        }

        let data_version = data_version(conn)?;
        if data_version == self.data_version {
            return Ok(ControlFlow::Continue(Moved::Nothing));
        }

        self.data_version = data_version;
        let before = std::mem::replace(&mut self.revision, revision_or_start(conn));
        Ok(ControlFlow::Continue(if self.revision == before {
            Moved::Nothing
        } else {
            Moved::Revision
        }))
    }
}

/// The store's revision. A store not yet migrated far enough to carry `store_meta`
/// has had no revision-bumping write, so it reads as the revision a new store starts
/// at, and a store created empty announces nothing.
fn revision_or_start(conn: &Connection) -> i64 {
    revision(conn).unwrap_or(0)
}

fn data_version(conn: &Connection) -> Result<i64, TrunkError> {
    conn.pragma_query_value(None, "data_version", |row| row.get(0))
        .map_err(sqlite_error)
}
