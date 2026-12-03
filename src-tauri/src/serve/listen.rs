//! `trunk serve --port <port>`: sessions on WebSocket connections that Tailscale
//! Serve forwards to the loopback interface.
//!
//! Each connection it lets in carries one session, the bytes of the standard stream
//! of a `trunk serve` it starts for that connection alone. So what a connection
//! opened is closed when its session ends, nothing one viewer chooses reaches another,
//! and a command running when a connection drops finishes, as it does when the
//! input of a session ends.

use std::collections::HashSet;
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

use super::door::{self, Refused};
use super::wire::{self, MESSAGE_BYTES};
use crate::tailscale::Tailscale;

/// How long a connection is given to send its request head.
const TIME_FOR_A_HEAD: Duration = Duration::from_secs(10);

/// How many connections are let in or refused at once. One more is closed at once,
/// so a caller that opens connections faster than they are refused holds no more
/// than these, each with one Tailscale client asked how the machine stands.
const ADMITTED_AT_ONCE: usize = 8;

/// Listen on the loopback interface at `port`, any free one for 0, until a signal
/// ends the listener, and return the exit status.
#[must_use]
pub fn run(port: u16, tailscale: Tailscale) -> i32 {
    tauri::async_runtime::block_on(async move {
        match listen(port, tailscale).await {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("trunk serve: {error}");
                1
            }
        }
    })
}

async fn listen(port: u16, tailscale: Tailscale) -> std::io::Result<()> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut hangup = signal(SignalKind::hangup())?;
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    say(&format!("listening on {}", listener.local_addr()?));
    let sessions = Sessions::default();
    let admitting = Arc::new(Semaphore::new(ADMITTED_AT_ONCE));

    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let Ok((connection, _)) = accepted else { continue };
                let Ok(admission) = Arc::clone(&admitting).try_acquire_owned() else {
                    say(&format!("turned away a connection, as {ADMITTED_AT_ONCE} wait to be let in"));
                    continue;
                };
                tokio::spawn(admit(connection, tailscale.clone(), sessions.clone(), admission));
            }
            _ = terminate.recv() => break,
            _ = interrupt.recv() => break,
            _ = hangup.recv() => break,
        }
    }

    drop(listener);
    sessions.end_each();
    tokio::select! {
        () = sessions.all_ended() => Ok(()),
        _ = terminate.recv() => std::process::exit(1),
        _ = interrupt.recv() => std::process::exit(1),
        _ = hangup.recv() => std::process::exit(1),
    }
}

/// Read the request on `connection` and serve a session on it when the door lets it
/// in. A request refused starts nothing. `admission` is held until then.
async fn admit(
    mut connection: TcpStream,
    tailscale: Tailscale,
    sessions: Sessions,
    admission: OwnedSemaphorePermit,
) {
    let Ok(Ok((head, rest))) = tokio::time::timeout(TIME_FOR_A_HEAD, head(&mut connection)).await
    else {
        return;
    };
    let accepted = match answer(&head, &tailscale, &sessions).await {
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
    drop(admission);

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
    tailscale: &Tailscale,
    sessions: &Sessions,
) -> Result<String, Refused> {
    let upgrade = door::Upgrade::read(head)?;
    let own = tailscale.status().await.map_err(|error| {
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
