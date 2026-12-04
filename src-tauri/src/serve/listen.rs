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
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, watch};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::Role;

use super::accounts::Directory;
use super::door::{self, Refused};
use super::last_exit;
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

/// What the listener waits on with a bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deadline {
    /// A connection's request head.
    Head,
    /// macOS's list of its accounts, read at start.
    Accounts,
    /// The Tailscale client's status.
    Tailscale,
}

impl Deadline {
    const fn duration(self) -> Duration {
        match self {
            Self::Head => TIME_FOR_A_HEAD,
            Self::Accounts => TIME_FOR_THE_ACCOUNTS,
            Self::Tailscale => TIME_FOR_TAILSCALE,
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

    /// Each deadline passes when a test writes its name, `head`, `accounts` or
    /// `tailscale`, as a line to the listener's standard input. A name written while nothing waits on
    /// that deadline passes the next wait on it.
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

    /// The deadlines a test has said passed and no wait has taken yet, by name.
    pub struct Told {
        head: Semaphore,
        accounts: Semaphore,
        tailscale: Semaphore,
    }

    impl Told {
        /// Read the names of passed deadlines from `input` on a thread of its own.
        pub fn reading(input: impl std::io::Read + Send + 'static) -> Arc<Self> {
            let told = Arc::new(Self {
                head: Semaphore::new(0),
                accounts: Semaphore::new(0),
                tailscale: Semaphore::new(0),
            });
            let telling = Arc::clone(&told);
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(input).lines() {
                    let Ok(line) = line else { return };
                    let deadline = match line.trim() {
                        "head" => Deadline::Head,
                        "accounts" => Deadline::Accounts,
                        "tailscale" => Deadline::Tailscale,
                        _ => continue,
                    };
                    telling.of(deadline).add_permits(1);
                }
            });

            told
        }

        pub async fn passed(&self, deadline: Deadline) {
            if let Ok(permit) = self.of(deadline).acquire().await {
                permit.forget();
            }
        }

        const fn of(&self, deadline: Deadline) -> &Semaphore {
            match deadline {
                Deadline::Head => &self.head,
                Deadline::Accounts => &self.accounts,
                Deadline::Tailscale => &self.tailscale,
            }
        }
    }
}

/// What the listener lets a connection in by.
#[derive(Clone)]
pub struct Admission {
    pub tailscale: Tailscale,
    pub deadlines: Deadlines,
    /// What every request's path starts with when Serve forwarded it, or `None`
    /// when it could not be read, which lets nothing in.
    pub secret: Option<Secret>,
}

/// What the listener checks before it listens, and where it says why it exited.
pub struct Start {
    /// The accounts on this Mac, of which only one may count.
    pub directory: Directory,
    /// The last-exit line.
    pub last_exit: PathBuf,
}

/// How many connections are let in or refused at once. One more is closed at once,
/// so a caller that opens connections faster than they are refused holds no more
/// than these, each with one Tailscale client asked how the machine stands.
const ADMITTED_AT_ONCE: usize = 8;

/// Listen on the loopback interface at `port`, any free one for 0, until a signal
/// ends the listener, when `start` lets it, and return the exit status. The
/// last-exit line says why it exited. A listener whose Trunk is updated under it
/// replaces itself with the new one, in the same process, rather than exit.
#[must_use]
pub fn run(port: u16, admission: Admission, start: &Start) -> i32 {
    let ended = Executable::now().map(Arc::new).and_then(|executable| {
        let listening = listen(port, admission, &start.directory, Arc::clone(&executable));
        tauri::async_runtime::block_on(listening).map(|ended| (ended, executable))
    });
    let (code, reason) = match ended {
        Ok((Ended::Told, _)) => (0, "ended when told to".to_owned()),
        Ok((Ended::Replaced, executable)) => failed(&format!(
            "the updated Trunk could not be started: {}",
            executable.replace_this_process()
        )),
        Err(error) => failed(&error.to_string()),
    };
    if let Err(error) = last_exit::write(&start.last_exit, &reason) {
        eprintln!("trunk serve: why it exited could not be written down: {error}");
    }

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
    /// Its Trunk was updated under it.
    Replaced,
}

/// The program a listener runs, and how it was when the listener started, so an
/// update that replaces it can be told.
struct Executable {
    path: PathBuf,
    identity: Option<Identity>,
    /// Told when a connection finds the program replaced.
    replaced: Notify,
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

        Ok(Self {
            path,
            identity,
            replaced: Notify::new(),
        })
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

async fn listen(
    port: u16,
    admission: Admission,
    directory: &Directory,
    executable: Arc<Executable>,
) -> std::io::Result<Ended> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut hangup = signal(SignalKind::hangup())?;
    let counted = directory
        .counted(admission.deadlines.passed(Deadline::Accounts))
        .await?;
    if counted.len() > 1 {
        let names: Vec<&str> = counted
            .iter()
            .map(|account| account.name.as_str())
            .collect();
        return Err(std::io::Error::other(format!(
            "this Mac does not share, as more than one account can sign in to it: {}",
            names.join(", ")
        )));
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    say(&format!("listening on {}", listener.local_addr()?));
    let sessions = Sessions::default();
    let admitting = Arc::new(Semaphore::new(ADMITTED_AT_ONCE));

    let ended = loop {
        tokio::select! {
            accepted = listener.accept() => {
                let Ok((connection, _)) = accepted else { continue };
                let Ok(place) = Arc::clone(&admitting).try_acquire_owned() else {
                    say(&format!("turned away a connection, as {ADMITTED_AT_ONCE} wait to be let in"));
                    continue;
                };
                let checking = Arc::clone(&executable);
                tokio::spawn(admit(connection, admission.clone(), checking, sessions.clone(), place));
            }
            () = executable.replaced.notified() => break Ended::Replaced,
            _ = terminate.recv() => break Ended::Told,
            _ = interrupt.recv() => break Ended::Told,
            _ = hangup.recv() => break Ended::Told,
        }
    };

    drop(listener);
    sessions.end_each();
    let told_again = || std::io::Error::other("told again to end while its sessions ended");
    tokio::select! {
        () = sessions.all_ended() => Ok(ended),
        _ = terminate.recv() => Err(told_again()),
        _ = interrupt.recv() => Err(told_again()),
        _ = hangup.recv() => Err(told_again()),
    }
}

/// Read the request on `connection` and serve a session on it when the door lets it
/// in. A request refused starts nothing. `place` is held until then.
async fn admit(
    mut connection: TcpStream,
    admission: Admission,
    executable: Arc<Executable>,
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
    let accepted = match answer(&head, &admission, &executable, &sessions).await {
        Ok(accepted) => accepted,
        Err(refused) => {
            eprintln!("trunk serve: refused a connection, as {refused}");
            let _ = connection.write_all(refused.response().as_bytes()).await;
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
    if let Err(error) = serve(socket, &sessions).await {
        eprintln!("trunk serve: a session could not be started: {error}");
    }
}

/// What the request head `head` is answered with: the response that lets it in, or
/// the refusal. Tailscale is asked how this machine stands only for an upgrade that
/// could be let in.
async fn answer(
    head: &[u8],
    admission: &Admission,
    executable: &Executable,
    sessions: &Sessions,
) -> Result<String, Refused> {
    if executable.is_replaced() {
        executable.replaced.notify_one();
        return Err(Refused::Updated);
    }
    let upgrade = door::Upgrade::read(head, admission.secret.as_ref())?;
    let asked = admission
        .tailscale
        .status_before(admission.deadlines.passed(Deadline::Tailscale));
    let own = asked.await.map_err(|error| {
        eprintln!("trunk serve: {error}");
        Refused::NoStatus
    })?;
    let accepted = upgrade.answer(&own)?;
    if sessions.are_ending() {
        return Err(Refused::Ending);
    }

    Ok(accepted)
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
async fn serve(socket: WebSocketStream<TcpStream>, sessions: &Sessions) -> std::io::Result<()> {
    let Some((mut session, mut ending)) = sessions.start()? else {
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
    ending: bool,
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
    /// Start a session, and return it with what says when it is to end, or `None`
    /// once the listener is ending.
    fn start(&self) -> std::io::Result<Option<(Child, watch::Receiver<bool>)>> {
        let mut running = self.running.lock().unwrap();
        if running.ending {
            return Ok(None);
        }

        let mut command = tokio::process::Command::new(std::env::current_exe()?);
        command
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        #[cfg(target_os = "macos")]
        crate::child::inherit_only_stdio(command.as_std_mut());
        let session = command.spawn()?;
        let id = session
            .id()
            .expect("a session not yet waited for has an id");
        running.ids.insert(id);
        drop(running);
        say(&format!("session {id} began"));

        Ok(Some((session, self.ending.subscribe())))
    }

    /// Whether the listener is ending, so that a session would not start.
    fn are_ending(&self) -> bool {
        self.running.lock().unwrap().ending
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
