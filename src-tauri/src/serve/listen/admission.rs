//! How a connection is let in: read, checked at the door, and given a session.

use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::protocol::Role;

use super::carry::carry;
use super::executable::Executable;
use super::refusal::Refusal;
use super::sessions::{Room, Sessions};
use super::{Ended, say};
use crate::serve::accounts::{Directory, OthersSignIn};
use crate::serve::deadlines::{Deadline, Deadlines};
use crate::serve::door::{self, Refused};
use crate::serve::refusals::Refusals;
use crate::serve::secret::Secret;
use crate::serve::wire;
use crate::tailscale::Tailscale;

/// What the listener lets a connection in by.
#[derive(Clone)]
pub(crate) struct Admission {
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

impl Admission {
    /// Who besides one account can sign in to this Mac, when anyone can.
    ///
    /// # Errors
    ///
    /// Returns why when the accounts cannot be read in time.
    pub(crate) async fn others(&self) -> std::io::Result<Option<OthersSignIn>> {
        let signs_in = self
            .directory
            .signs_in(self.deadlines.passed(Deadline::Accounts))
            .await?;

        Ok(signs_in.others())
    }
}

/// How many sessions a listener runs at once. Each costs a process of about 26 MB
/// with one repository open, so sixteen hold about 420 MB, and one person's devices,
/// each with a window or two on this Mac, stay well below it. One more upgrade is
/// answered `429 Too Many Requests`, which the viewer shows as the machine serving as
/// many windows as it can.
pub(crate) const SESSIONS_AT_ONCE: usize = 16;

/// How many sessions `TRUNK_SERVE_SESSIONS` in `variable` lets run at once, in a
/// build for tests, and `SESSIONS_AT_ONCE` otherwise.
#[must_use]
pub(crate) fn sessions_at_once(variable: impl Fn(&str) -> Option<String>) -> usize {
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

/// The connections being let in, and what each needs.
#[derive(Clone)]
pub(crate) struct Admissions {
    by: Admission,
    executable: Arc<Executable>,
    sessions: Sessions,
    places: Arc<Semaphore>,
    ends: UnboundedSender<Ended>,
}

impl Admissions {
    /// Refusing one connection may end the listener, which `ends` is told.
    pub(super) fn new(
        by: Admission,
        executable: Arc<Executable>,
        sessions: Sessions,
        ends: UnboundedSender<Ended>,
    ) -> Self {
        Self {
            by,
            executable,
            sessions,
            places: Arc::new(Semaphore::new(ADMITTED_AT_ONCE)),
            ends,
        }
    }

    /// Let `connection` in on a task of its own, or close it at once when every place
    /// is taken.
    pub(super) fn begin(&self, connection: TcpStream) {
        let Ok(place) = Arc::clone(&self.places).try_acquire_owned() else {
            say(&format!(
                "turned away a connection, as {ADMITTED_AT_ONCE} wait to be let in"
            ));
            return;
        };

        tokio::spawn(self.clone().admit(connection, place));
    }

    /// Whether no viewer is being let in or served, so the listener can start again
    /// without cutting one off. A connection holds a place in `places` while it is read
    /// and checked, takes its room before it gives the place back, and holds the room
    /// until its session runs. The places are read first: once none is held, no
    /// connection can take a room before the sessions are read, since only the loop that
    /// asks this hands out places.
    pub(crate) fn nobody_served(&self) -> bool {
        let none_checked = self.places.available_permits() == ADMITTED_AT_ONCE;

        none_checked && self.sessions.none_running()
    }

    /// Read the request on `connection` and serve a session on it when the door lets it
    /// in. A request refused starts nothing. `place` is held until then.
    async fn admit(self, mut connection: TcpStream, place: OwnedSemaphorePermit) {
        let read = tokio::select! {
            read = head(&mut connection) => read,
            () = self.by.deadlines.passed(Deadline::Head) => return,
        };
        let Ok((head, rest)) = read else {
            return;
        };

        let (accepted, room) = match self.answer(&head).await {
            Ok(accepted) => accepted,
            Err(refusal) => return self.refuse(connection, refusal).await,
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
        if let Err(error) = carry(socket, &self.sessions, room).await {
            eprintln!("trunk serve: a session could not be started: {error}");
        }
    }

    async fn refuse(&self, mut connection: TcpStream, refusal: Refusal) {
        self.by
            .refusals
            .record(&format!("refused a connection, as {refusal}"));
        let _ = connection
            .write_all(refusal.refused.response().as_bytes())
            .await;

        // The listener ends once told, so it is told only after the refusal
        // is written, or the viewer sees the connection close unanswered.
        if let Some(ended) = refusal.ending() {
            let _ = self.ends.send(ended);
        }
    }

    /// What the request head `head` is answered with: the response that lets it in,
    /// with the room its session takes, or the refusal. Tailscale is asked how this
    /// machine stands only for an upgrade that passed every check of the request, and
    /// only an upgrade from the owner has the accounts counted or ends the listener for
    /// an update, so no other connection makes the listener start a process or stop.
    async fn answer(&self, head: &[u8]) -> Result<(String, Room), Refusal> {
        let admission = &self.by;
        let upgrade = door::Upgrade::read(head, admission.secret.as_ref())?;
        let asked = admission
            .tailscale
            .status_before(admission.deadlines.passed(Deadline::Tailscale));
        let own = asked.await.map_err(|error| Refusal {
            refused: Refused::NoStatus,
            cause: Some(error.to_string()),
        })?;
        let accepted = upgrade.answer(&own)?;
        if self.executable.is_replaced() {
            return Err(Refused::Updated.into());
        }

        match admission.others().await {
            Ok(None) => {}
            Ok(Some(others)) => return Err(Refused::OthersSignIn(others).into()),
            Err(error) => {
                return Err(Refusal {
                    refused: Refused::NoAccounts,
                    cause: Some(error.to_string()),
                });
            }
        }
        let room = self.sessions.room(admission.sessions_at_once)?;

        Ok((accepted, room))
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
