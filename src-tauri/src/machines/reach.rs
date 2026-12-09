//! How this Trunk reaches the Trunk on another machine: a WebSocket to Tailscale Serve
//! there, which forwards it to `trunk serve --port` (`docs/architecture/serve-wire.md`,
//! under Listening and The viewing side).

use std::io::{self, Cursor, Read, Write};
use std::sync::{Arc, mpsc};

use futures_util::{SinkExt, StreamExt};
use rustls::ClientConfig;
use rustls::pki_types::{CertificateDer, ServerName};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::{self, Message};

use super::Cut;
use crate::serve::SERVE_PORT;
use crate::serve::wire::{self, MESSAGE_BYTES};
use crate::tailscale::Tailscale;

/// How many messages wait to be sent before a write waits for the link, as a write
/// to a pipe waits once the pipe is full.
const WAITING_TO_BE_SENT: usize = 16;

/// What reaches another machine.
#[derive(Clone)]
pub struct Settings(Route);

#[derive(Clone)]
enum Route {
    /// Through Tailscale, as the client on this machine says it stands on its
    /// tailnet.
    Tailnet {
        tailscale: Tailscale,
        #[cfg(feature = "test-util")]
        stand_in: StandIn,
    },
    /// Over the input and output of a program started for each connection, with the
    /// machine's name as its argument.
    #[cfg(feature = "test-util")]
    Program(std::path::PathBuf),
}

/// What a test puts in the place of the tailnet: where every machine is reached, in
/// place of its name there, and a root to trust beside the system's.
#[cfg(feature = "test-util")]
#[derive(Clone)]
struct StandIn {
    at: Option<String>,
    root: Option<std::path::PathBuf>,
}

#[cfg(feature = "test-util")]
impl StandIn {
    /// What `TRUNK_TAILNET_AT` and `TRUNK_TAILNET_ROOT` name in `variable`.
    fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            at: variable("TRUNK_TAILNET_AT"),
            root: variable("TRUNK_TAILNET_ROOT").map(Into::into),
        }
    }

    /// Where the machine whose name on the tailnet is `name` is reached.
    fn address(&self, name: &str) -> String {
        if let Some(at) = &self.at {
            return at.clone();
        }

        format!("{name}:{SERVE_PORT}")
    }

    /// The roots trusted beside the system's.
    fn roots(&self) -> io::Result<Vec<CertificateDer<'static>>> {
        if let Some(root) = &self.root {
            use rustls::pki_types::pem::PemObject;

            return CertificateDer::pem_file_iter(root)
                .and_then(Iterator::collect)
                .map_err(io::Error::other);
        }

        Ok(Vec::new())
    }
}

/// One connection's stream: what the Trunk there writes, what is written to it, and
/// what holds it open. Dropping `held` closes the connection, and `cut` ends its
/// output as a close does.
pub struct Carrier {
    pub output: Box<dyn Read + Send>,
    pub input: Box<dyn Write + Send>,
    pub held: Box<dyn Send>,
    pub cut: Cut,
}

impl Settings {
    /// What reaches another machine through the Tailscale client on this machine,
    /// found as `Tailscale::from_environment` finds it with `variable` and
    /// `installed`. `None` when there is none, and a Trunk without one reaches no
    /// machine. A Trunk built for a test reaches every machine where
    /// `TRUNK_TAILNET_AT` says, when it says, and trusts the root in the file
    /// `TRUNK_TAILNET_ROOT` names.
    pub fn from_environment(
        variable: impl Fn(&str) -> Option<String>,
        installed: impl Fn(&std::path::Path) -> bool,
    ) -> Option<Self> {
        let tailscale = Tailscale::from_environment(&variable, installed)?;

        Some(Self(Route::Tailnet {
            tailscale,
            #[cfg(feature = "test-util")]
            stand_in: StandIn::from_environment(variable),
        }))
    }

    /// The Tailscale client this reaches machines through, `None` when it reaches
    /// them some other way.
    #[must_use]
    pub const fn tailscale(&self) -> Option<&Tailscale> {
        match &self.0 {
            Route::Tailnet { tailscale, .. } => Some(tailscale),
            #[cfg(feature = "test-util")]
            Route::Program(_) => None,
        }
    }

    /// What reaches every machine by starting `program` with the machine's name, and
    /// reading and writing the stream over its output and input.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn program(program: impl Into<std::path::PathBuf>) -> Self {
        Self(Route::Program(program.into()))
    }

    /// The stream to the Trunk on `machine`. A failure to reach it arrives as the
    /// error its output is read with, before any byte.
    ///
    /// # Errors
    ///
    /// Returns why when nothing could be started to reach it.
    pub fn reach(&self, machine: &str) -> io::Result<Carrier> {
        match &self.0 {
            Route::Tailnet {
                tailscale,
                #[cfg(feature = "test-util")]
                stand_in,
            } => {
                let tailscale = tailscale.clone();
                #[cfg(feature = "test-util")]
                let stand_in = stand_in.clone();
                let machine = machine.to_owned();

                Ok(carried(async move {
                    dial(
                        &tailscale,
                        #[cfg(feature = "test-util")]
                        &stand_in,
                        &machine,
                    )
                    .await
                }))
            }
            #[cfg(feature = "test-util")]
            Route::Program(program) => run(program, machine),
        }
    }
}

/// A WebSocket to the Trunk on `machine`, as Serve there forwards it.
type Socket = WebSocketStream<tokio_rustls::client::TlsStream<TcpStream>>;

/// The stream over the socket `dialed` opens, carried by a task of its own until
/// either end closes it or the stream is let go of.
fn carried(dialed: impl Future<Output = io::Result<Socket>> + Send + 'static) -> Carrier {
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

/// Open a WebSocket to the Trunk on `machine`, through Serve on its name on the
/// tailnet, trusting the certificate Serve answers with as the system trusts it.
async fn dial(
    tailscale: &Tailscale,
    #[cfg(feature = "test-util")] stand_in: &StandIn,
    machine: &str,
) -> io::Result<Socket> {
    if !is_a_machine_name(machine) {
        return Err(needing_a_change("it is no name a machine can have"));
    }
    let status = tailscale.status().await.map_err(|failure| {
        if crate::tailscale::may_pass(&failure) {
            failure
        } else {
            needing_a_change(&failure.to_string())
        }
    })?;
    let name = format!("{machine}.{}", status.suffix);
    if name.eq_ignore_ascii_case(&status.name) {
        return Err(needing_a_change(
            "it is this machine, whose repositories open here without the tailnet",
        ));
    }
    match status.is_own(machine) {
        Some(true) => {}
        Some(false) if status.login.is_none() => {
            return Err(needing_a_change(
                "this machine is tagged in Tailscale, so no machine is its own",
            ));
        }
        Some(false) => {
            return Err(needing_a_change(
                "it is not signed in to Tailscale with this machine's login",
            ));
        }
        None => return Err(needing_a_change("the tailnet has no machine by that name")),
    }

    #[cfg(feature = "test-util")]
    let (address, roots) = (stand_in.address(&name), stand_in.roots()?);
    #[cfg(not(feature = "test-util"))]
    let (address, roots) = (format!("{name}:{SERVE_PORT}"), Vec::new());
    let tcp = TcpStream::connect(address).await.map_err(|failure| {
        if failure.kind() == io::ErrorKind::ConnectionRefused {
            needing_a_change_as("Trunk is not sharing there", Unreached::NotSharing)
        } else {
            could_not_be_reached()
        }
    })?;

    upgrade(tcp, &name, trusting(roots)?).await
}

/// The WebSocket to Trunk that Serve at `name` forwards, over `tcp`, once Serve's
/// certificate is one `trusted` trusts.
async fn upgrade(tcp: TcpStream, name: &str, trusted: ClientConfig) -> io::Result<Socket> {
    let server = ServerName::try_from(name.to_owned())
        .map_err(|_| needing_a_change(&format!("{name} is no name a machine can have")))?;
    let tls = TlsConnector::from(Arc::new(trusted))
        .connect(server, tcp)
        .await
        .map_err(|failure| {
            let untrusted = failure
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<rustls::Error>())
                .is_some_and(|tls| matches!(tls, rustls::Error::InvalidCertificate(_)));
            if untrusted {
                needing_a_change("it answered with a certificate this machine does not trust")
            } else {
                could_not_be_reached()
            }
        })?;

    let (socket, _) = tokio_tungstenite::client_async_with_config(
        format!("wss://{name}:{SERVE_PORT}/"),
        tls,
        Some(wire::carrying()),
    )
    .await
    .map_err(|failure| refused(&failure))?;

    Ok(socket)
}

/// Whether `machine` can be a machine's short name on a tailnet: a DNS label of
/// letters, digits and hyphens, neither starting nor ending with a hyphen.
fn is_a_machine_name(machine: &str) -> bool {
    (1..=63).contains(&machine.len())
        && machine
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        && !machine.starts_with('-')
        && !machine.ends_with('-')
}

/// What trusts a certificate the system trusts, or one of `roots` signed.
fn trusting(roots: Vec<CertificateDer<'static>>) -> io::Result<ClientConfig> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier =
        rustls_platform_verifier::Verifier::new_with_extra_roots(roots, Arc::clone(&provider))
            .map_err(io::Error::other)?;

    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth())
}

/// Why the upgrade `failure` ended, in words a user is shown.
fn refused(failure: &tungstenite::Error) -> io::Error {
    let tungstenite::Error::Http(response) = failure else {
        return could_not_be_reached();
    };

    match response.status().as_u16() {
        403 => {
            needing_a_change("it lets in only devices signed in to Tailscale with its own login")
        }
        502 => needing_a_change_as(
            "Trunk's background service there stopped",
            Unreached::NotServing,
        ),
        429 => needing_a_change_as(
            "Trunk there serves as many windows as it can at once, so close one of them",
            Unreached::Full,
        ),
        503 => passing_as(
            "Tailscale there did not say who may come in, or Trunk there is stopping",
            Unreached::Busy,
        ),
        404 => passing_as(
            "it answered 404 where Trunk was expected",
            Unreached::BrokenSharing,
        ),
        status => passing(&format!("it answered {status} where Trunk was expected")),
    }
}

/// Whether `failure` to reach a machine stays until something changes on this
/// machine, in Tailscale, or on the machine itself, so a later try alone does not
/// mend it.
pub fn needs_a_change(failure: &io::Error) -> bool {
    let Some(inner) = failure.get_ref() else {
        return false;
    };

    inner.is::<NeedsAChange>()
}

/// What kept a machine from being reached, as the window tells one case from another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unreached {
    /// Nothing listens where Serve would, so Trunk there is not sharing.
    NotSharing,
    /// The try was given up before the machine answered: asleep, or a firewall
    /// drops the connection.
    NoAnswer,
    /// It runs another version of Trunk than this one.
    OtherVersion,
    /// It serves as many windows as it can.
    Full,
    /// It cannot take a connection right now.
    Busy,
    /// Sharing is set up there, but nothing listens behind it.
    NotServing,
    /// Its listener cannot read what admits a window, so sharing there needs turning
    /// off and on again.
    BrokenSharing,
    /// Any other reason, which its words say.
    Other,
}

/// What kept a machine from being reached in `failure`.
#[must_use]
pub fn unreached(failure: &io::Error) -> Unreached {
    if failure.kind() == io::ErrorKind::TimedOut {
        return Unreached::NoAnswer;
    }
    let inner = failure.get_ref();
    if let Some(NeedsAChange(_, reason)) = inner.and_then(|inner| inner.downcast_ref()) {
        return *reason;
    }
    if let Some(Passing(_, reason)) = inner.and_then(|inner| inner.downcast_ref()) {
        return *reason;
    }

    Unreached::Other
}

/// A failure to reach a machine, in words a user is shown, that a later try alone
/// does not mend.
#[derive(Debug)]
struct NeedsAChange(String, Unreached);

impl std::fmt::Display for NeedsAChange {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for NeedsAChange {}

/// A failure to reach a machine, in words a user is shown, that a later try may
/// mend, for a reason the window tells apart.
#[derive(Debug)]
struct Passing(String, Unreached);

impl std::fmt::Display for Passing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Passing {}

/// A failure to reach a machine that a later try may mend.
fn could_not_be_reached() -> io::Error {
    passing("it could not be reached")
}

/// A failure to reach a machine, in words a user is shown, that a later try may
/// mend.
fn passing(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, why)
}

/// A failure to reach a machine for `reason`, in words a user is shown, that a later
/// try may mend.
fn passing_as(why: &str, reason: Unreached) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, Passing(why.into(), reason))
}

/// A failure to reach a machine, in words a user is shown, that a later try alone
/// does not mend.
pub(super) fn needing_a_change(why: &str) -> io::Error {
    needing_a_change_as(why, Unreached::Other)
}

/// A failure to reach a machine for `reason`, in words a user is shown, that a later
/// try alone does not mend.
pub(super) fn needing_a_change_as(why: &str, reason: Unreached) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotConnected,
        NeedsAChange(why.into(), reason),
    )
}

/// What the Trunk there wrote, as a stream: the bytes of each message in turn, then
/// the failure to reach it or the end.
struct Arriving {
    arriving: mpsc::Receiver<io::Result<Vec<u8>>>,
    unread: Cursor<Vec<u8>>,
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
struct Departing(mpsc::SyncSender<Vec<u8>>);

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

/// The stream over `program`'s output and input, started with `machine` as its
/// argument and ended when the stream is let go of.
#[cfg(feature = "test-util")]
fn run(program: &std::path::Path, machine: &str) -> io::Result<Carrier> {
    use std::process::Stdio;

    let mut command = trunk_git::child::command(program);
    command
        .arg(machine)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn()?;
    let output = child.stdout.take().expect("the child's output is piped");
    let input = child.stdin.take().expect("the child's input is piped");
    let running = Arc::new(std::sync::Mutex::new(Some(child)));
    let cut = Arc::clone(&running);

    Ok(Carrier {
        output: Box::new(output),
        input: Box::new(input),
        held: Box::new(Ended(running)),
        cut: Box::new(move || {
            if let Some(child) = cut.lock().unwrap().as_mut() {
                let _ = child.kill();
            }
        }),
    })
}

/// A program that is ended and waited for when this is dropped. It is held here
/// until then, so cutting the link ends this program and never another that
/// took its id.
#[cfg(feature = "test-util")]
struct Ended(Arc<std::sync::Mutex<Option<std::process::Child>>>);

#[cfg(feature = "test-util")]
impl Drop for Ended {
    fn drop(&mut self) {
        let taken = self.0.lock().unwrap().take();
        if let Some(mut child) = taken {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_reads_each_message_in_turn_and_ends_when_they_do() {
        let (arrived, arriving) = mpsc::channel();
        arrived.send(Ok(b"ab".to_vec())).unwrap();
        arrived.send(Ok(Vec::new())).unwrap();
        arrived.send(Ok(b"c\n".to_vec())).unwrap();
        drop(arrived);
        let mut stream = Arriving {
            arriving,
            unread: Cursor::default(),
        };

        let mut read = String::new();
        stream.read_to_string(&mut read).unwrap();

        assert_eq!(read, "abc\n");
    }

    #[test]
    fn a_write_longer_than_a_message_carries_goes_in_messages_no_longer() {
        let (sent, sending) = mpsc::sync_channel(8);
        let mut departing = Departing(sent);

        departing
            .write_all(&vec![b'x'; 2 * MESSAGE_BYTES + 1])
            .unwrap();
        drop(departing);

        let lengths: Vec<usize> = sending.iter().map(|message| message.len()).collect();
        assert_eq!(lengths, [MESSAGE_BYTES, MESSAGE_BYTES, 1]);
    }

    fn answered(status: u16) -> String {
        let response = tungstenite::http::Response::builder()
            .status(status)
            .body(None)
            .unwrap();

        refused(&tungstenite::Error::Http(Box::new(response))).to_string()
    }

    #[test]
    fn a_machine_that_lets_only_its_owner_in_says_so() {
        assert_eq!(
            answered(403),
            "it lets in only devices signed in to Tailscale with its own login"
        );
    }

    #[test]
    fn a_machine_whose_tailscale_cannot_say_who_may_come_in_says_so() {
        assert_eq!(
            answered(503),
            "Tailscale there did not say who may come in, or Trunk there is stopping"
        );
    }

    #[test]
    fn a_machine_serving_as_many_windows_as_it_can_says_so() {
        assert_eq!(
            answered(429),
            "Trunk there serves as many windows as it can at once, so close one of them"
        );
    }

    #[test]
    fn a_machine_with_nothing_behind_its_serve_mapping_has_its_background_service_stopped() {
        assert_eq!(answered(502), "Trunk's background service there stopped");
    }

    #[test]
    fn a_machine_that_answers_as_trunk_does_not_names_its_answer() {
        assert_eq!(answered(404), "it answered 404 where Trunk was expected");
    }

    #[test]
    fn a_machine_whose_connection_fails_before_it_answers_could_not_be_reached() {
        let failure = refused(&tungstenite::Error::ConnectionClosed).to_string();

        assert_eq!(failure, "it could not be reached");
    }

    #[test]
    fn a_machine_that_could_not_be_reached_may_be_reached_by_trying_again() {
        let failure = refused(&tungstenite::Error::ConnectionClosed);

        assert!(!needs_a_change(&failure));
    }

    macro_rules! answered_needing_a_change {
        ($($name:ident: $status:expr => $needs:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let response = tungstenite::http::Response::builder()
                        .status($status)
                        .body(None)
                        .unwrap();

                    let failure = refused(&tungstenite::Error::Http(Box::new(response)));

                    assert_eq!(needs_a_change(&failure), $needs);
                }
            )*
        };
    }

    answered_needing_a_change! {
        a_machine_that_lets_only_its_owner_in_needs_a_change_first: 403 => true;
        a_machine_serving_as_many_windows_as_it_can_needs_a_change_first: 429 => true;
        a_machine_with_nothing_behind_its_serve_mapping_needs_a_change_first: 502 => true;
        a_machine_whose_trunk_may_be_stopping_may_be_reached_by_trying_again: 503 => false;
        a_machine_that_answers_as_trunk_does_not_may_be_reached_by_trying_again: 404 => false;
    }

    macro_rules! answered_as {
        ($($name:ident: $status:expr => $reason:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let response = tungstenite::http::Response::builder()
                        .status($status)
                        .body(None)
                        .unwrap();

                    let failure = refused(&tungstenite::Error::Http(Box::new(response)));

                    assert_eq!(unreached(&failure), $reason);
                }
            )*
        };
    }

    answered_as! {
        a_machine_serving_as_many_windows_as_it_can_is_full: 429 => Unreached::Full;
        a_machine_with_nothing_behind_its_serve_mapping_is_not_serving: 502 => Unreached::NotServing;
        a_machine_that_cannot_take_a_connection_now_is_busy: 503 => Unreached::Busy;
        a_machine_whose_listener_has_no_secret_has_broken_sharing: 404 => Unreached::BrokenSharing;
        a_machine_that_lets_only_its_owner_in_is_unreached_otherwise: 403 => Unreached::Other;
        a_machine_answering_as_nothing_trunk_says_is_unreached_otherwise: 418 => Unreached::Other;
    }

    #[test]
    fn a_machine_whose_connection_fails_before_it_answers_is_unreached_otherwise() {
        let failure = refused(&tungstenite::Error::ConnectionClosed);

        assert_eq!(unreached(&failure), Unreached::Other);
    }

    #[test]
    fn a_try_given_up_before_the_machine_answered_had_no_answer() {
        let failure = io::Error::new(io::ErrorKind::TimedOut, "it did not answer in time");

        assert_eq!(unreached(&failure), Unreached::NoAnswer);
    }

    /// A Tailscale client that prints `status`, in a folder that lasts as long as
    /// the first value does.
    fn tailscale_printing(status: &serde_json::Value) -> (tempfile::TempDir, std::path::PathBuf) {
        let client = tempfile::tempdir().unwrap();
        let printed = client.path().join("status.json");
        std::fs::write(&printed, status.to_string()).unwrap();
        let program = client.path().join("tailscale");
        std::fs::write(
            &program,
            format!("#!/bin/sh\ncat '{}'\n", printed.display()),
        )
        .unwrap();
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();

        (client, program)
    }

    /// Why the stream to `machine` failed, in words, through a Tailscale client that
    /// prints `status`, when it fails before any connection is made.
    fn reached_through(status: &serde_json::Value, machine: &str) -> String {
        failed_through(status, machine).to_string()
    }

    /// How the stream to `machine` failed, through a Tailscale client that prints
    /// `status`, when it fails before any connection is made.
    fn failed_through(status: &serde_json::Value, machine: &str) -> io::Error {
        let (_client, program) = tailscale_printing(status);
        let settings =
            Settings::from_environment(|_| Some(program.display().to_string()), |_| false).unwrap();

        let mut carrier = settings.reach(machine).unwrap();

        carrier.output.read(&mut [0; 8]).unwrap_err()
    }

    /// How the stream to delta failed, through a Tailscale client that says delta
    /// is this login's, when Serve on delta is reached at `at`.
    fn failed_dialing(at: &str) -> io::Error {
        let (_client, program) = tailscale_printing(&signed_in(7, &[]));
        let settings = Settings::from_environment(
            |variable| match variable {
                "TRUNK_TAILNET_AT" => Some(at.to_owned()),
                "TRUNK_TAILNET_ROOT" => None,
                _ => Some(program.display().to_string()),
            },
            |_| false,
        )
        .unwrap();

        let mut carrier = settings.reach("delta").unwrap();

        carrier.output.read(&mut [0; 8]).unwrap_err()
    }

    /// An address on this machine where nothing listens, so a connection to it is
    /// refused.
    fn where_nothing_listens() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();

        listener.local_addr().unwrap().to_string()
    }

    fn signed_in(self_user: u64, self_tags: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "BackendState": "Running",
            "Self": { "UserID": self_user, "DNSName": "here.tail1234.ts.net.", "Tags": self_tags },
            "User": { "7": { "LoginName": "ada@example.com" } },
            "Peer": {
                "nodekey:1": { "UserID": 7, "DNSName": "delta.tail1234.ts.net." },
                "nodekey:2": { "UserID": 8, "DNSName": "eve-laptop.tail1234.ts.net." },
            },
            "CurrentTailnet": { "MagicDNSSuffix": "tail1234.ts.net" },
        })
    }

    #[test]
    fn a_name_no_machine_can_have_is_refused_before_tailscale_is_asked() {
        let failure = reached_through(&serde_json::json!("not a status"), "a b");

        assert_eq!(failure, "it is no name a machine can have");
    }

    #[test]
    fn a_machine_signed_in_with_another_login_is_not_dialed() {
        assert_eq!(
            reached_through(&signed_in(7, &[]), "eve-laptop"),
            "it is not signed in to Tailscale with this machine's login"
        );
    }

    #[test]
    fn a_name_of_this_machine_is_not_dialed() {
        for name in ["here", "Here"] {
            assert_eq!(
                reached_through(&signed_in(7, &[]), name),
                "it is this machine, whose repositories open here without the tailnet"
            );
        }
    }

    #[test]
    fn a_name_the_tailnet_has_no_machine_by_is_not_dialed() {
        assert_eq!(
            reached_through(&signed_in(7, &[]), "nowhere"),
            "the tailnet has no machine by that name"
        );
    }

    #[test]
    fn tailscale_still_starting_on_this_machine_may_be_reached_by_trying_again() {
        let mut starting = signed_in(7, &[]);
        starting["BackendState"] = serde_json::json!("Starting");

        let failure = failed_through(&starting, "delta");

        assert!(!needs_a_change(&failure), "{failure}");
    }

    #[test]
    fn a_machine_this_one_may_not_dial_needs_a_change_first() {
        for (status, machine) in [
            (signed_in(7, &[]), "eve-laptop"),
            (signed_in(7, &[]), "here"),
            (signed_in(7, &[]), "nowhere"),
            (signed_in(9, &["tag:ci"]), "delta"),
        ] {
            let failure = failed_through(&status, machine);

            assert!(needs_a_change(&failure), "{machine}: {failure}");
        }
    }

    #[test]
    fn tailscale_not_connected_on_this_machine_needs_a_change_first() {
        let mut stopped = signed_in(7, &[]);
        stopped["BackendState"] = serde_json::json!("Stopped");

        let failure = failed_through(&stopped, "delta");

        assert_eq!(
            failure.to_string(),
            "Tailscale is not connected on this machine"
        );
        assert!(needs_a_change(&failure));
    }

    #[test]
    fn a_machine_that_refuses_the_connection_needs_a_change_first() {
        let failure = failed_dialing(&where_nothing_listens());

        assert_eq!(failure.to_string(), "Trunk is not sharing there");
        assert!(needs_a_change(&failure));
        assert_eq!(unreached(&failure), Unreached::NotSharing);
    }

    #[test]
    fn a_machine_that_cannot_be_connected_to_otherwise_may_answer_a_later_try() {
        let failure = failed_dialing("255.255.255.255:47801");

        assert_eq!(failure.to_string(), "it could not be reached");
        assert!(!needs_a_change(&failure));
    }

    #[test]
    fn a_tagged_machine_dials_no_machine() {
        assert_eq!(
            reached_through(&signed_in(9, &["tag:ci"]), "delta"),
            "this machine is tagged in Tailscale, so no machine is its own"
        );
    }

    #[test]
    fn a_stream_whose_machine_could_not_be_reached_reads_why() {
        let (arrived, arriving) = mpsc::channel();
        arrived.send(Err(could_not_be_reached())).unwrap();
        let mut stream = Arriving {
            arriving,
            unread: Cursor::default(),
        };

        let failure = stream.read(&mut [0; 8]).unwrap_err();

        assert_eq!(failure.to_string(), "it could not be reached");
    }
}
