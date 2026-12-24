use std::io::{self, Cursor, Read, Write};
use std::sync::{Arc, mpsc};

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

use crate::machines::Cut;
use crate::serve::wire::MESSAGE_BYTES;

/// One connection's stream: what the Trunk there writes, what is written to it, and
/// what holds it open. Dropping `held` closes the connection, and `cut` ends its
/// output as a close does.
pub(crate) struct Carrier {
    pub output: Box<dyn Read + Send>,
    pub input: Box<dyn Write + Send>,
    pub held: Box<dyn Send>,
    pub cut: Cut,
}

/// How many messages wait to be sent before a write waits for the link, as a write
/// to a pipe waits once the pipe is full.
const WAITING_TO_BE_SENT: usize = 16;

/// A WebSocket to the Trunk on `machine`, as Serve there forwards it.
pub(super) type Socket = WebSocketStream<tokio_rustls::client::TlsStream<TcpStream>>;

/// The stream over the socket `dialed` opens, carried by a task of its own until
/// either end closes it or the stream is let go of.
pub(super) fn carried(
    dialed: impl Future<Output = io::Result<Socket>> + Send + 'static,
) -> Carrier {
    let (arrived, arriving) = mpsc::channel();
    let (written, to_send) = mpsc::sync_channel(WAITING_TO_BE_SENT);
    let (sent, sending) = tokio::sync::mpsc::channel(WAITING_TO_BE_SENT);
    std::thread::Builder::new()
        .name("machine-writes".into())
        .spawn(move || {
            for message in to_send {
                if sent.blocking_send(message).is_err() {
                    return;
                }
            }
        })
        .expect("a thread for a connection's writes starts");
    let cutting = Arc::new(tokio::sync::Notify::new());
    let cut = Arc::clone(&cutting);
    let carrying = tauri::async_runtime::spawn(async move {
        match dialed.await {
            Ok(socket) => carry(socket, &arrived, sending, &cutting).await,
            Err(failure) => {
                let _ = arrived.send(Err(failure));
            }
        }
    });

    Carrier {
        output: Box::new(Arriving {
            arriving,
            unread: Cursor::default(),
        }),
        input: Box::new(Departing(written)),
        held: Box::new(Carrying(carrying)),
        cut: Box::new(move || cut.notify_one()),
    }
}

/// Hand each message `socket` brings to `arrived` and send each message `sending`
/// brings, until either side has ended or `cut` is told to end it.
async fn carry(
    socket: Socket,
    arrived: &mpsc::Sender<io::Result<Vec<u8>>>,
    mut sending: tokio::sync::mpsc::Receiver<Vec<u8>>,
    cut: &tokio::sync::Notify,
) {
    let (mut toward, mut from) = socket.split();

    loop {
        tokio::select! {
            () = cut.notified() => return,
            message = from.next() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    if arrived.send(Ok(bytes.into())).is_err() {
                        return;
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
            bytes = sending.recv() => {
                let Some(bytes) = bytes else {
                    let _ = toward.close().await;
                    return;
                };
                if toward.send(Message::Binary(bytes.into())).await.is_err() {
                    return;
                }
            }
        }
    }
}

/// What the Trunk there wrote, as a stream: the bytes of each message in turn, then
/// the failure to reach it or the end.
pub(super) struct Arriving {
    pub(super) arriving: mpsc::Receiver<io::Result<Vec<u8>>>,
    pub(super) unread: Cursor<Vec<u8>>,
}

impl Read for Arriving {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self.unread.position() == self.unread.get_ref().len() as u64 {
            let Ok(bytes) = self.arriving.recv() else {
                return Ok(0);
            };
            self.unread = Cursor::new(bytes?);
        }

        self.unread.read(buffer)
    }
}

/// What is written to the Trunk there, in messages no longer than one carries. A
/// write waits while the link is behind, as a write to a full pipe does.
pub(super) struct Departing(mpsc::SyncSender<Vec<u8>>);

impl Write for Departing {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let message = &bytes[..bytes.len().min(MESSAGE_BYTES)];
        self.0
            .send(message.to_vec())
            .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))?;

        Ok(message.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The task that carries a connection, stopped when this is dropped, which closes
/// the socket.
struct Carrying(tauri::async_runtime::JoinHandle<()>);

impl Drop for Carrying {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[cfg(test)]
mod tests;
