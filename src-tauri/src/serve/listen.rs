//! `trunk serve --port <port>`: sessions on WebSocket connections that Tailscale
//! Serve forwards to the loopback interface.
//!
//! Each connection it lets in carries one session, the bytes of the standard stream
//! of a `trunk serve` it starts for that connection alone. So what a connection
//! opened is closed when its session ends, nothing one viewer chooses reaches another,
//! and a command running when a connection drops finishes, as it does when the
//! input of a session ends.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, watch};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::Role;

use super::TIME_FOR_SESSIONS;
use super::accounts::{Directory, OthersSignIn};
use super::arrivals::Arrivals;
use super::door::{self, Refused};
use super::last_exit;
use super::refusals::Refusals;
use super::secret::Secret;
use super::wire::{self, MESSAGE_BYTES};
use crate::tailscale::Tailscale;

/// How long a connection is given to send its request head.
const TIME_FOR_A_HEAD: Duration = Duration::from_secs(10);

/// How long macOS is given to list its accounts. dscl lists them in about 10 ms.
const TIME_FOR_THE_ACCOUNTS: Duration = Duration::from_secs(5);

/// How long the Tailscale client is given to say how this machine stands. It answers
/// from the daemon beside it, so one that takes longer is stuck.
const TIME_FOR_TAILSCALE: Duration = Duration::from_secs(5);

/// How often a listener looks whether its Trunk was updated, so that one no session
/// runs on starts the new one before a viewer connects and meets a refusal. Each look
/// reads one file's metadata.
const TIME_BETWEEN_LOOKS_FOR_AN_UPDATE: Duration = Duration::from_secs(2);

/// How long the listener waits after it could not take a connection. What stops it,
/// such as no file descriptor left, passes once a session ends rather than at once.
const TIME_BEFORE_A_RETRY: Duration = Duration::from_secs(1);

/// What the listener waits on with a bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deadline {
    /// A connection's request head.
    Head,
    /// macOS's list of its accounts, read at start and at each upgrade.
    Accounts,
    /// The Tailscale client's status.
    Tailscale,
    /// The sessions told to end once the listener's Trunk was updated.
    Sessions,
    /// The next look whether the listener's Trunk was updated.
    Update,
    /// The next try at taking a connection, after one that failed.
    Retry,
}

impl Deadline {
    const fn duration(self) -> Duration {
        match self {
            Self::Head => TIME_FOR_A_HEAD,
            Self::Accounts => TIME_FOR_THE_ACCOUNTS,
            Self::Tailscale => TIME_FOR_TAILSCALE,
            Self::Sessions => TIME_FOR_SESSIONS,
            Self::Update => TIME_BETWEEN_LOOKS_FOR_AN_UPDATE,
            Self::Retry => TIME_BEFORE_A_RETRY,
        }
    }
}

/// What tells the listener that a wait it bounds has run out.
#[derive(Clone)]
pub struct Deadlines(Source);

#[derive(Clone)]
enum Source {
    Clock,
    #[cfg(feature = "test-util")]
    Input(Arc<told::Told>),
}

impl Deadlines {
    /// Each deadline passes once its time has gone by on the machine's clock.
    #[must_use]
    pub const fn by_the_clock() -> Self {
        Self(Source::Clock)
    }

    /// The deadlines `TRUNK_SERVE_DEADLINES` in `variable` asks for: told by the
    /// listener's input when it says `input`, and by the clock otherwise.
    #[must_use]
    pub fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        #[cfg(feature = "test-util")]
        if variable("TRUNK_SERVE_DEADLINES").as_deref() == Some("input") {
            return Self::told_by_input();
        }
        #[cfg(not(feature = "test-util"))]
        let _ = variable;

        Self::by_the_clock()
    }

    /// Each deadline passes when a test writes its name, `head`, `tailscale`, `sessions`
    /// or `update`, as a line to the listener's standard input. A name written while
    /// nothing waits on that deadline passes the next wait on it. The accounts a
    /// test names are read from a file at once, so their deadline never passes.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn told_by_input() -> Self {
        Self(Source::Input(told::Told::reading(std::io::stdin())))
    }

    /// Returns once `deadline` has passed.
    pub async fn passed(&self, deadline: Deadline) {
        match &self.0 {
            Source::Clock => tokio::time::sleep(deadline.duration()).await,
            #[cfg(feature = "test-util")]
            Source::Input(told) => told.passed(deadline).await,
        }
    }
}

#[cfg(feature = "test-util")]
mod told {
    use std::io::BufRead;
    use std::sync::Arc;

    use tokio::sync::Semaphore;

    use super::Deadline;

    /// Each deadline a test tells, by the name it writes.
    const NAMED: [(&str, Deadline); 4] = [
        ("head", Deadline::Head),
        ("tailscale", Deadline::Tailscale),
        ("sessions", Deadline::Sessions),
        ("update", Deadline::Update),
    ];

    /// The deadlines a test has said passed and no wait has taken yet, by name.
    pub struct Told {
        head: Semaphore,
        tailscale: Semaphore,
        sessions: Semaphore,
        update: Semaphore,
    }

    impl Told {
        /// Read the names of passed deadlines from `input` on a thread of its own.
        pub fn reading(input: impl std::io::Read + Send + 'static) -> Arc<Self> {
            let told = Arc::new(Self {
                head: Semaphore::new(0),
                tailscale: Semaphore::new(0),
                sessions: Semaphore::new(0),
                update: Semaphore::new(0),
            });
            let telling = Arc::clone(&told);
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(input).lines() {
                    let Ok(line) = line else { return };
                    let Some(&(_, deadline)) = NAMED.iter().find(|(name, _)| *name == line.trim())
                    else {
                        continue;
                    };
                    if let Some(passing) = telling.of(deadline) {
                        passing.add_permits(1);
                    }
                }
            });

            told
        }

        /// Returns once a test has told `deadline` passed, and says so, so the test
        /// can tell a wait it told has taken the name it wrote.
        pub async fn passed(&self, deadline: Deadline) {
            let Some(passing) = self.of(deadline) else {
                return std::future::pending().await;
            };

            if let Ok(permit) = passing.acquire().await {
                permit.forget();
            }
            if let Some((name, _)) = NAMED.iter().find(|(_, named)| *named == deadline) {
                super::say(&format!("passed {name}"));
            }
        }

        /// What a test tells by when `deadline` passes, or `None` for one no test
        /// tells.
        const fn of(&self, deadline: Deadline) -> Option<&Semaphore> {
            match deadline {
                Deadline::Head => Some(&self.head),
                Deadline::Accounts | Deadline::Retry => None,
                Deadline::Tailscale => Some(&self.tailscale),
                Deadline::Sessions => Some(&self.sessions),
                Deadline::Update => Some(&self.update),
            }
        }
    }
}

/// What the listener lets a connection in by.
#[derive(Clone)]
pub struct Admission {
    pub tailscale: Tailscale,
    pub deadlines: Deadlines,
    /// The accounts on this Mac, of which only one may count, at start and at each
    /// upgrade.
    pub directory: Arc<Directory>,
    /// How many sessions run at once.
    pub sessions_at_once: usize,
    /// What every request's path starts with when Serve forwarded it, or `None`
    /// when it could not be read, which lets nothing in.
    pub secret: Option<Secret>,
    /// Where it keeps why it refused each connection.
    pub refusals: Arc<Refusals>,
}

/// How many sessions a listener runs at once. Each costs a process of about 26 MB
/// with one repository open, so sixteen hold about 420 MB, and one person's devices,
/// each with a window or two on this Mac, stay well below it. One more upgrade is
/// answered `429 Too Many Requests`, which the viewer shows as the machine serving as
/// many windows as it can.
pub const SESSIONS_AT_ONCE: usize = 16;

/// How many sessions `TRUNK_SERVE_SESSIONS` in `variable` lets run at once, in a
/// build for tests, and `SESSIONS_AT_ONCE` otherwise.
#[must_use]
pub fn sessions_at_once(variable: impl Fn(&str) -> Option<String>) -> usize {
    #[cfg(feature = "test-util")]
    if let Some(count) = variable("TRUNK_SERVE_SESSIONS").and_then(|count| count.parse().ok()) {
        return count;
    }
    #[cfg(not(feature = "test-util"))]
    let _ = variable;

    SESSIONS_AT_ONCE
}

/// How many connections are let in or refused at once. One more is closed at once,
/// so a caller that opens connections faster than they are refused holds no more
/// than these, each with one Tailscale client asked how the machine stands.
const ADMITTED_AT_ONCE: usize = 8;

/// Listen on the loopback interface at `port`, any free one for 0, until a signal
/// ends the listener or this Mac may no longer share, and return the exit status,
/// writing why it exited to the last-exit line at `last_exit`. A listener whose
/// Trunk is updated under it replaces itself with the new one, in the same process,
/// rather than exit.
///
/// Every stop it means, told to or because the Mac may not share, exits 0, so
/// launchd, which starts the listener again only when it fails, leaves it stopped.
/// A failure exits 1.
#[must_use]
pub fn run(port: u16, admission: Admission, last_exit: &std::path::Path) -> i32 {
    let ended = Executable::now().map(Arc::new).and_then(|executable| {
        let listening = listen(port, admission, Arc::clone(&executable));
        tauri::async_runtime::block_on(listening).map(|ended| (ended, executable))
    });
    let (code, reason) = match ended {
        Ok((Ended::Told, _)) => (0, "ended when told to".to_owned()),
        Ok((Ended::ToldAgain, _)) => (0, "told again to end while its sessions ended".to_owned()),
        Ok((Ended::OthersSignIn(others), _)) => {
            (0, format!("this Mac does not share, as {others}"))
        }
        Ok((Ended::Replaced, executable)) => {
            let error = executable.replace_this_process();
            failed(&format!("the updated Trunk could not be started: {error}"))
        }
        Err(error) => failed(&error.to_string()),
    };
    last_exit::record(last_exit, &reason);

    code
}

/// Say on standard error why the listener failed, and return its exit status and
/// that reason.
fn failed(reason: &str) -> (i32, String) {
    eprintln!("trunk serve: {reason}");
    (1, reason.to_owned())
}

/// Why a listener stopped listening.
enum Ended {
    /// A signal told it to.
    Told,
    /// A second signal told it to while its sessions ended.
    ToldAgain,
    /// Someone besides one account can sign in to this Mac.
    OthersSignIn(OthersSignIn),
    /// Its Trunk was updated under it.
    Replaced,
}

/// The program a listener runs, and how it was when the listener started, so an
/// update that replaces it can be told.
struct Executable {
    path: PathBuf,
    identity: Option<Identity>,
}

/// What tells one file at a path from another put there in its place.
#[derive(PartialEq, Eq)]
struct Identity {
    device: u64,
    inode: u64,
    modified: (i64, i64),
}

impl Executable {
    fn now() -> std::io::Result<Self> {
        let path = std::env::current_exe()?;
        let identity = Identity::of(&path);

        Ok(Self { path, identity })
    }

    /// Whether another program now stands at the path this one started from. A path
    /// that holds nothing, as when the app was moved to the Bin, is no update to
    /// start.
    fn is_replaced(&self) -> bool {
        Identity::of(&self.path).is_some_and(|now| self.identity.as_ref() != Some(&now))
    }

    /// Run the program now at the path, with the arguments and environment this
    /// one had, in this process. Returns only why it could not.
    fn replace_this_process(&self) -> std::io::Error {
        use std::os::unix::process::CommandExt;

        std::process::Command::new(&self.path)
            .args(std::env::args_os().skip(1))
            .exec()
    }
}

impl Identity {
    fn of(path: &std::path::Path) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;

        let metadata = std::fs::metadata(path).ok()?;
        Some(Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
        })
    }
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
async fn listen(
    port: u16,
    admission: Admission,
    executable: Arc<Executable>,
) -> std::io::Result<Ended> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut hangup = signal(SignalKind::hangup())?;
    if let Some(others) = others(&admission).await? {
        return Ok(Ended::OthersSignIn(others));
    }

    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    say(&format!("listening on {}", listener.local_addr()?));
    let mut arrivals = Arrivals::new(
        async move || listener.accept().await.map(|(connection, _)| connection),
        admission.deadlines.clone(),
        Arc::clone(&admission.refusals),
    );
    let sessions = Sessions::default();
    let admitting = Arc::new(Semaphore::new(ADMITTED_AT_ONCE));
    let (ends, mut ended_by) = tokio::sync::mpsc::unbounded_channel();
    let mut update_waits = false;
    // Made once per look rather than on every turn of the loop, so connections that
    // keep arriving do not put the look off.
    let look = admission.deadlines.passed(Deadline::Update);
    tokio::pin!(look);

    let ended = loop {
        tokio::select! {
            connection = arrivals.next() => {
                let Ok(place) = Arc::clone(&admitting).try_acquire_owned() else {
                    say(&format!("turned away a connection, as {ADMITTED_AT_ONCE} wait to be let in"));
                    continue;
                };
                let checking = Arc::clone(&executable);
                tokio::spawn(admit(connection, admission.clone(), checking, ends.clone(), sessions.clone(), place));
            }
            Some(ended) = ended_by.recv() => break ended,
            () = &mut look => {
                look.set(admission.deadlines.passed(Deadline::Update));
                if executable.is_replaced() {
                    if nobody_served(&sessions, &admitting) {
                        break Ended::Replaced;
                    }
                    if !update_waits {
                        say("updated, starts again once no viewer is served or let in");
                        update_waits = true;
                    }
                }
            }
            _ = terminate.recv() => break Ended::Told,
            _ = interrupt.recv() => break Ended::Told,
            _ = hangup.recv() => break Ended::Told,
        }
    };

    drop(arrivals);
    sessions.end_each();
    let waited = async {
        if matches!(ended, Ended::Replaced) {
            tokio::select! {
                () = sessions.all_ended() => {}
                () = admission.deadlines.passed(Deadline::Sessions) => {}
            }
        } else {
            sessions.all_ended().await;
        }
    };
    tokio::select! {
        () = waited => Ok(ended),
        _ = terminate.recv() => Ok(Ended::ToldAgain),
        _ = interrupt.recv() => Ok(Ended::ToldAgain),
        _ = hangup.recv() => Ok(Ended::ToldAgain),
    }
}

/// Who besides one account can sign in to this Mac, when anyone can.
///
/// # Errors
///
/// Returns why when the accounts cannot be read in time.
async fn others(admission: &Admission) -> std::io::Result<Option<OthersSignIn>> {
    let signs_in = admission
        .directory
        .signs_in(admission.deadlines.passed(Deadline::Accounts))
        .await?;

    Ok(signs_in.others())
}

/// Whether no viewer is being let in or served, so the listener can start again
/// without cutting one off. A connection holds a place in `admitting` while it is read
/// and checked, takes its room before it gives the place back, and holds the room
/// until its session runs. The places are read first: once none is held, no
/// connection can take a room before the sessions are read, since only the loop that
/// asks this hands out places.
fn nobody_served(sessions: &Sessions, admitting: &Semaphore) -> bool {
    let none_checked = admitting.available_permits() == ADMITTED_AT_ONCE;

    none_checked && sessions.none_running()
}

/// Read the request on `connection` and serve a session on it when the door lets it
/// in. A request refused starts nothing. `place` is held until then.
async fn admit(
    mut connection: TcpStream,
    admission: Admission,
    executable: Arc<Executable>,
    ends: UnboundedSender<Ended>,
    sessions: Sessions,
    place: OwnedSemaphorePermit,
) {
    let read = tokio::select! {
        read = head(&mut connection) => read,
        () = admission.deadlines.passed(Deadline::Head) => return,
    };
    let Ok((head, rest)) = read else {
        return;
    };

    let (accepted, room) = match answer(&head, &admission, &executable, &sessions).await {
        Ok(accepted) => accepted,
        Err(refusal) => {
            admission
                .refusals
                .record(&format!("refused a connection, as {refusal}"));
            let refused = refusal.refused;
            let _ = connection.write_all(refused.response().as_bytes()).await;
            // The listener ends once told, so it is told only after the refusal
            // is written, or the viewer sees the connection close unanswered.
            if let Some(ended) = ending(refused) {
                let _ = ends.send(ended);
            }
            return;
        }
    };
    if connection.write_all(accepted.as_bytes()).await.is_err() {
        return;
    }
    drop(place);

    let socket = WebSocketStream::from_partially_read(
        connection,
        rest,
        Role::Server,
        Some(wire::carrying()),
    )
    .await;
    if let Err(error) = serve(socket, &sessions, room).await {
        eprintln!("trunk serve: a session could not be started: {error}");
    }
}

/// A refusal, and the error that caused it when one did.
struct Refusal {
    refused: Refused,
    cause: Option<String>,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.cause {
            Some(cause) => write!(formatter, "{}: {cause}", self.refused),
            None => self.refused.fmt(formatter),
        }
    }
}

impl From<Refused> for Refusal {
    fn from(refused: Refused) -> Self {
        Self {
            refused,
            cause: None,
        }
    }
}

/// What the request head `head` is answered with: the response that lets it in,
/// with the room its session takes, or the refusal. Tailscale is asked how this
/// machine stands only for an upgrade that passed every check of the request, and
/// only an upgrade from the owner has the accounts counted or ends the listener for
/// an update, so no other connection makes the listener start a process or stop.
async fn answer(
    head: &[u8],
    admission: &Admission,
    executable: &Executable,
    sessions: &Sessions,
) -> Result<(String, Room), Refusal> {
    let upgrade = door::Upgrade::read(head, admission.secret.as_ref())?;
    let asked = admission
        .tailscale
        .status_before(admission.deadlines.passed(Deadline::Tailscale));
    let own = asked.await.map_err(|error| Refusal {
        refused: Refused::NoStatus,
        cause: Some(error.to_string()),
    })?;
    let accepted = upgrade.answer(&own)?;
    if executable.is_replaced() {
        return Err(Refused::Updated.into());
    }

    match others(admission).await {
        Ok(None) => {}
        Ok(Some(others)) => return Err(Refused::OthersSignIn(others).into()),
        Err(error) => {
            return Err(Refusal {
                refused: Refused::NoAccounts,
                cause: Some(error.to_string()),
            });
        }
    }
    let room = sessions.room(admission.sessions_at_once)?;

    Ok((accepted, room))
}

/// Why the listener ends once `refused` is written, when it does.
fn ending(refused: Refused) -> Option<Ended> {
    match refused {
        Refused::Updated => Some(Ended::Replaced),
        Refused::OthersSignIn(others) => Some(Ended::OthersSignIn(others)),
        _ => None,
    }
}

/// The request head on `connection`, and the bytes read past it. An error when the
/// connection ends first or the head is longer than the door reads.
async fn head(connection: &mut TcpStream) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    let mut read = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        if let Some(end) = read.windows(4).position(|window| window == b"\r\n\r\n") {
            let rest = read.split_off(end + 4);
            return Ok((read, rest));
        }
        if read.len() > door::LONGEST_HEAD {
            return Err(std::io::Error::other("the request head is too long"));
        }

        let more = connection.read(&mut chunk).await?;
        if more == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        read.extend_from_slice(&chunk[..more]);
    }
}

/// Carry a session of a `trunk serve` started for `socket` alone, until either ends.
/// Once the listener is ending, no session starts, and one running is told to end.
async fn serve(
    socket: WebSocketStream<TcpStream>,
    sessions: &Sessions,
    room: Room,
) -> std::io::Result<()> {
    let Some((mut session, mut ending)) = sessions.start(room)? else {
        return Ok(());
    };
    let id = session
        .id()
        .expect("a session not yet waited for has an id");
    let input = session.stdin.take().expect("the session's input is piped");
    let output = session
        .stdout
        .take()
        .expect("the session's output is piped");

    let (sink, stream) = socket.split();
    let mut reading = tokio::spawn(into_session(stream, input));
    let carrying = from_session(output, sink);
    tokio::pin!(carrying);
    let mut told_to_end = false;
    loop {
        tokio::select! {
            () = &mut carrying => break,
            _ = ending.wait_for(|ending| *ending), if !told_to_end => {
                told_to_end = true;
                // SAFETY: `kill` takes a process id and a signal number and touches
                // no memory of ours. This task owns the session and has not waited
                // for it, so the id is still the session's.
                unsafe {
                    libc::kill(id.cast_signed(), libc::SIGTERM);
                }
            }
        }
    }
    reading.abort();
    let _ = (&mut reading).await;
    let status = session.wait().await;
    sessions.ended(id, status);

    Ok(())
}

/// Write what the viewer sends to the session's input, and close that input once the
/// viewer has closed the connection or it has failed, which ends the session once
/// each command it took has answered.
async fn into_session(
    mut stream: futures_util::stream::SplitStream<WebSocketStream<TcpStream>>,
    mut input: ChildStdin,
) {
    while let Some(Ok(message)) = stream.next().await {
        let bytes = match message {
            Message::Binary(bytes) => bytes,
            Message::Text(text) => text.into(),
            Message::Close(_) => break,
            Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => continue,
        };
        if input.write_all(&bytes).await.is_err() {
            break;
        }
    }
}

/// Send the session's output to the viewer until the session ends or the connection
/// fails, then close the connection.
async fn from_session(
    mut output: ChildStdout,
    mut sink: futures_util::stream::SplitSink<WebSocketStream<TcpStream>, Message>,
) {
    let mut chunk = vec![0; MESSAGE_BYTES];
    loop {
        let read = match output.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        if sink
            .send(Message::Binary(chunk[..read].to_vec().into()))
            .await
            .is_err()
        {
            return;
        }
    }

    let _ = sink.close().await;
}

/// Write `line` on standard output, which says what the listener does. The listener
/// goes on when nothing reads it.
fn say(line: &str) {
    use std::io::Write;

    let _ = writeln!(std::io::stdout(), "{line}");
}

/// The sessions running, by process id, and whether the listener is ending.
#[derive(Clone)]
struct Sessions {
    running: Arc<Mutex<Running>>,
    changed: Arc<Notify>,
    ending: Arc<watch::Sender<bool>>,
}

#[derive(Default)]
struct Running {
    ids: HashSet<u32>,
    /// Sessions let in and not yet started.
    rooms: usize,
    ending: bool,
}

/// The place a session let in holds among those that run at once, from the
/// response that lets it in until it starts or fails to.
struct Room(Arc<Mutex<Running>>);

impl Drop for Room {
    fn drop(&mut self) {
        self.0.lock().unwrap().rooms -= 1;
    }
}

impl Default for Sessions {
    fn default() -> Self {
        Self {
            running: Arc::default(),
            changed: Arc::default(),
            ending: Arc::new(watch::Sender::new(false)),
        }
    }
}

impl Sessions {
    /// A room for a session, when fewer than `at_once` run or are let in and the
    /// listener is not ending.
    ///
    /// # Errors
    ///
    /// Returns the refusal when there is none.
    fn room(&self, at_once: usize) -> Result<Room, Refused> {
        let mut running = self.running.lock().unwrap();
        if running.ending {
            return Err(Refused::Ending);
        }
        if running.ids.len() + running.rooms >= at_once {
            return Err(Refused::Full);
        }
        running.rooms += 1;
        drop(running);

        Ok(Room(Arc::clone(&self.running)))
    }

    /// Start a session in `room`, and return it with what says when it is to end,
    /// or `None` once the listener is ending.
    fn start(&self, room: Room) -> std::io::Result<Option<(Child, watch::Receiver<bool>)>> {
        let mut running = self.running.lock().unwrap();
        running.rooms -= 1;
        std::mem::forget(room);
        if running.ending {
            return Ok(None);
        }

        let mut command =
            tokio::process::Command::from(trunk_git::child::command(std::env::current_exe()?));
        command
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let session = command.spawn()?;
        let id = session
            .id()
            .expect("a session not yet waited for has an id");
        running.ids.insert(id);
        drop(running);
        say(&format!("session {id} began"));

        Ok(Some((session, self.ending.subscribe())))
    }

    fn ended(&self, id: u32, status: std::io::Result<std::process::ExitStatus>) {
        self.running.lock().unwrap().ids.remove(&id);
        match status {
            Ok(status) => say(&format!("session {id} ended, {status}")),
            Err(error) => say(&format!("session {id} ended, {error}")),
        }
        self.changed.notify_waiters();
    }

    /// Start no more sessions, and tell each one running to end, which it does once
    /// each command it took has answered.
    fn end_each(&self) {
        self.running.lock().unwrap().ending = true;
        self.ending.send_replace(true);
    }

    /// Whether no session runs or has been let in.
    fn none_running(&self) -> bool {
        let running = self.running.lock().unwrap();

        running.ids.is_empty() && running.rooms == 0
    }

    /// Returns once no session runs.
    async fn all_ended(&self) {
        loop {
            let changed = self.changed.notified();
            if self.running.lock().unwrap().ids.is_empty() {
                return;
            }
            changed.await;
        }
    }
}
