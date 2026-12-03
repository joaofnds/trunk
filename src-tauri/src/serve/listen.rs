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
use tokio::sync::Notify;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::Role;

use super::door::{self, Refused};
use crate::tailscale::Tailscale;

/// How long a connection is given to send its request head.
const TIME_FOR_A_HEAD: Duration = Duration::from_secs(10);

/// How many bytes of a session's output go in one message at most.
const MESSAGE_BYTES: usize = 64 * 1024;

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

    loop {
        tokio::select! {
            accepted = listener.accept() => {
                if let Ok((connection, _)) = accepted {
                    tokio::spawn(admit(connection, tailscale.clone(), sessions.clone()));
                }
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
/// in. A request refused starts nothing.
async fn admit(mut connection: TcpStream, tailscale: Tailscale, sessions: Sessions) {
    let Ok(Ok((head, rest))) = tokio::time::timeout(TIME_FOR_A_HEAD, head(&mut connection)).await
    else {
        return;
    };
    let answered = match tailscale.status().await {
        Ok(own) => door::answer(&head, &own),
        Err(error) => {
            eprintln!("trunk serve: refused a connection, as {error}");
            Err(Refused::NotTheOwner)
        }
    };
    let accepted = match answered {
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

    let socket = WebSocketStream::from_partially_read(connection, rest, Role::Server, None).await;
    if let Err(error) = serve(socket, &sessions).await {
        eprintln!("trunk serve: a session could not be started: {error}");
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
async fn serve(socket: WebSocketStream<TcpStream>, sessions: &Sessions) -> std::io::Result<()> {
    let mut session = tokio::process::Command::new(std::env::current_exe()?)
        .arg("serve")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let input = session.stdin.take().expect("the session's input is piped");
    let output = session
        .stdout
        .take()
        .expect("the session's output is piped");
    let id = sessions.began(&session);

    let (sink, stream) = socket.split();
    let mut reading = tokio::spawn(into_session(stream, input));
    from_session(output, sink).await;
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

/// Write `line` on standard output, which says what the listener does. Nobody reading
/// it stops nothing.
fn say(line: &str) {
    use std::io::Write;

    let _ = writeln!(std::io::stdout(), "{line}");
}

/// The sessions running, by process id.
#[derive(Clone, Default)]
struct Sessions {
    running: Arc<Mutex<HashSet<u32>>>,
    changed: Arc<Notify>,
}

impl Sessions {
    /// Note a session that began, and return its process id.
    fn began(&self, session: &Child) -> u32 {
        let id = session
            .id()
            .expect("a session not yet waited for has an id");
        self.running.lock().unwrap().insert(id);
        say(&format!("session {id} began"));

        id
    }

    fn ended(&self, id: u32, status: std::io::Result<std::process::ExitStatus>) {
        self.running.lock().unwrap().remove(&id);
        match status {
            Ok(status) => say(&format!("session {id} ended, {status}")),
            Err(error) => say(&format!("session {id} ended, {error}")),
        }
        self.changed.notify_waiters();
    }

    /// Tell each session running to end, which it does once each command it took has
    /// answered.
    fn end_each(&self) {
        for &id in self.running.lock().unwrap().iter() {
            // SAFETY: `kill` takes a process id and a signal number and touches no
            // memory of ours. The id is a child not yet waited for, so it is no other
            // process's.
            unsafe {
                libc::kill(id.cast_signed(), libc::SIGTERM);
            }
        }
    }

    /// Returns once no session runs.
    async fn all_ended(&self) {
        loop {
            let changed = self.changed.notified();
            if self.running.lock().unwrap().is_empty() {
                return;
            }
            changed.await;
        }
    }
}
