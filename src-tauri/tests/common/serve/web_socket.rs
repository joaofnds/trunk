use std::io::Write;
use std::sync::mpsc::{Receiver, Sender, channel};

use super::stream::{PipeReader, PipeWriter, pipe_holding};
use super::viewer::Viewer;
use crate::common::waiting::DEADLINE;

pub(crate) const SECRET: &str = "0123456789abcdef0123456789abcdef";

pub(crate) fn through_serve(path: &str) -> String {
    format!("/{SECRET}{path}")
}

pub(crate) type Login<'a> = Option<&'a str>;

pub(crate) const FROM_GAMMA: &str = "X-Forwarded-For: 100.101.102.103\r\n";

pub(crate) struct Upgrading {
    answer: Receiver<u16>,
    sending: Sending,
    from_server: PipeReader,
}

impl Upgrading {
    pub(super) fn start(address: String, request: String) -> Self {
        let (to_server, from_viewer) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
        let (written, from_server) = pipe_holding(1024);
        let (answered, answer) = channel();
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(carry(address, request, answered, from_viewer, written));
        });

        Self {
            answer,
            sending: Sending(to_server),
            from_server,
        }
    }

    pub(crate) fn answered(self) -> Result<Viewer, u16> {
        let status = self
            .answer
            .recv_timeout(DEADLINE)
            .expect("the listener answers");
        if status != 101 {
            return Err(status);
        }

        Ok(Viewer::connect(self.sending, self.from_server))
    }
}

pub(super) fn status_of(status_line: &str) -> u16 {
    status_line
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("no status in {status_line:?}"))
}

struct Sending(tokio::sync::mpsc::UnboundedSender<Vec<u8>>);

impl Write for Sending {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let message = &bytes[..bytes.len().min(64 * 1024)];
        self.0
            .send(message.to_vec())
            .map(|()| message.len())
            .map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

async fn carry(
    address: String,
    request: String,
    answered: Sender<u16>,
    mut from_viewer: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>,
    mut written: PipeWriter,
) {
    use futures_util::{SinkExt, StreamExt};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    use tokio_tungstenite::tungstenite::Message as Frame;
    use tokio_tungstenite::tungstenite::protocol::Role;

    let mut connection = tokio::net::TcpStream::connect(address).await.unwrap();
    connection.write_all(request.as_bytes()).await.unwrap();
    let mut response = tokio::io::BufReader::new(connection);
    let mut status_line = String::new();
    response.read_line(&mut status_line).await.unwrap();
    let status = status_of(&status_line);
    let _ = answered.send(status);
    if status != 101 {
        return;
    }

    let mut header = String::new();
    while header != "\r\n" {
        header.clear();
        response.read_line(&mut header).await.unwrap();
    }

    let socket = tokio_tungstenite::WebSocketStream::from_raw_socket(
        response.into_inner(),
        Role::Client,
        None,
    )
    .await;
    let (mut sink, mut stream) = socket.split();
    loop {
        tokio::select! {
            message = stream.next() => match message {
                Some(Ok(Frame::Binary(bytes))) => {
                    if written.write_all(&bytes).is_err() {
                        return;
                    }
                }
                Some(Ok(Frame::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
            sent = from_viewer.recv() => {
                let Some(bytes) = sent else {
                    let _ = sink.close().await;
                    return;
                };
                if sink.send(Frame::Binary(bytes.into())).await.is_err() {
                    return;
                }
            }
        }
    }
}
