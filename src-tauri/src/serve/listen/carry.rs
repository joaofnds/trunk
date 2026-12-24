//! One session's bytes, from the viewer's connection to a process and back.

use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::process::{ChildStdin, ChildStdout};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

use super::sessions::{Room, Sessions};
use crate::serve::wire::MESSAGE_BYTES;

/// Carry a session of a `trunk serve` started for `socket` alone, until either ends.
/// Once the listener is ending, no session starts, and one running is told to end.
pub(super) async fn carry(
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
    let sending = from_session(output, sink);
    tokio::pin!(sending);
    let mut told_to_end = false;
    loop {
        tokio::select! {
            () = &mut sending => break,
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
async fn into_session(mut stream: SplitStream<WebSocketStream<TcpStream>>, mut input: ChildStdin) {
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
    mut sink: SplitSink<WebSocketStream<TcpStream>, Message>,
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
