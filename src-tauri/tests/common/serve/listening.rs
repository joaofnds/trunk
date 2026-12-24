use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::process::ChildStdin;
use std::sync::mpsc::Receiver;

use super::server::Server;
use super::tailscale_stand_in::TailscaleStandIn;
use super::viewer::Viewer;
use super::waiting::DEADLINE;
use super::web_socket::{FROM_GAMMA, Login, Upgrading, status_of, through_serve};

/// A running `trunk serve --port`, reached as Tailscale Serve reaches it.
pub(crate) struct Listening {
    pub server: Server,
    pub tailscale: TailscaleStandIn,
    pub(super) address: String,
    pub(super) lines: Receiver<String>,
    pub(super) said: Vec<String>,
    pub(super) deadlines: ChildStdin,
}

impl Listening {
    /// Tell a listener whose deadlines are told that `deadline` has passed.
    pub(crate) fn passes(&mut self, deadline: &str) {
        writeln!(self.deadlines, "{deadline}").unwrap();
    }

    /// Open a WebSocket as Serve forwards one from this machine itself, whose own
    /// address it names as the source.
    ///
    /// # Errors
    ///
    /// The status the listener refused the upgrade with.
    pub(crate) fn upgrade_from_this_machine(&self, login: Login) -> Result<Viewer, u16> {
        self.send_upgrade(login, "X-Forwarded-For: 100.111.161.6\r\n", "")
            .answered()
    }

    /// Open a WebSocket as one does that reached the listener's port without
    /// Tailscale Serve, from another account or a container on its machine, whose
    /// path does not start with the secret.
    ///
    /// # Errors
    ///
    /// The status the listener refused the upgrade with.
    pub(crate) fn upgrade_not_through_serve(&self, login: Login) -> Result<Viewer, u16> {
        self.send_upgrade_to("/", login, FROM_GAMMA, "").answered()
    }

    /// Open a WebSocket to the listener as Tailscale Serve forwards one from a device
    /// signed in as `login`, and read the session's first message.
    ///
    /// # Errors
    ///
    /// The status the listener refused the upgrade with.
    pub(crate) fn upgrade(&self, login: Login) -> Result<Viewer, u16> {
        self.upgrade_with(login, "")
    }

    /// Open a WebSocket as a web page at `origin` does from a device signed in as
    /// `login`, which its browser sends with the page's origin.
    ///
    /// # Errors
    ///
    /// The status the listener refused the upgrade with.
    pub(crate) fn upgrade_from_a_web_page(
        &self,
        login: Login,
        origin: &str,
    ) -> Result<Viewer, u16> {
        self.upgrade_with(login, &format!("Origin: {origin}\r\n"))
    }

    /// Start opening a WebSocket as `upgrade` does, and return what finishes it.
    pub(crate) fn upgrade_waiting(&self, login: Login) -> Upgrading {
        self.send_upgrade(login, FROM_GAMMA, "")
    }

    fn upgrade_with(&self, login: Login, extra: &str) -> Result<Viewer, u16> {
        self.send_upgrade(login, FROM_GAMMA, extra).answered()
    }

    fn send_upgrade(&self, login: Login, source: &str, extra: &str) -> Upgrading {
        self.send_upgrade_to(&through_serve("/"), login, source, extra)
    }

    fn send_upgrade_to(&self, path: &str, login: Login, source: &str, extra: &str) -> Upgrading {
        let login = login.map_or_else(String::new, |login| {
            format!("Tailscale-User-Login: {login}\r\n")
        });
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: delta.tail1234.ts.net:47801\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{login}{source}{extra}\r\n"
        );

        Upgrading::start(self.address.clone(), request)
    }

    /// Open a connection that sends nothing, as one stuck before its request does.
    pub(crate) fn connect_saying_nothing(&self) -> TcpStream {
        TcpStream::connect(&self.address).unwrap()
    }

    /// Tell a listener whose deadlines are told to look whether its Trunk was
    /// updated, and return once it has, so whatever the look said is in `said`
    /// before anything the test does next reaches it.
    pub(crate) fn looks(&mut self) {
        let looked = self.looked() + 1;
        self.passes("update");
        while self.looked() < looked {
            self.hear();
        }
    }

    fn looked(&self) -> usize {
        self.said
            .iter()
            .filter(|line| *line == "passed update")
            .count()
    }

    /// Returns once the listener has said a line that starts with `start`.
    pub(crate) fn says(&mut self, start: &str) {
        while !self.said.iter().any(|line| line.starts_with(start)) {
            self.hear();
        }
    }

    /// Send `request` as it is, and return the response's status.
    pub(crate) fn request(&self, request: &str) -> u16 {
        let mut connection = TcpStream::connect(&self.address).unwrap();
        connection.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        BufReader::new(connection).read_line(&mut response).unwrap();

        status_of(&response)
    }

    /// The process of each session that began, running or ended, in the order they
    /// began, once the listener has said so of `count`.
    pub(crate) fn sessions(&mut self, count: usize) -> Vec<u32> {
        let began = |said: &[String]| -> Vec<u32> {
            said.iter()
                .filter_map(|line| line.strip_prefix("session ")?.strip_suffix(" began"))
                .map(|pid| pid.parse().unwrap())
                .collect()
        };
        while began(&self.said).len() < count {
            self.hear();
        }

        began(&self.said)
    }

    /// Returns once the listener has said the session `pid` ended.
    pub(crate) fn ended(&mut self, pid: u32) {
        self.says(&format!("session {pid} ended"));
    }

    /// Wait until the listener says it listens again, as it does once it has
    /// replaced itself, reach it where it listens now, and return what it said
    /// before that, from where the test last read.
    pub(crate) fn listening_again(&mut self) -> Vec<String> {
        let mut before = Vec::new();
        loop {
            let line = self.hear();
            let again = line.strip_prefix("listening on ").map(str::to_owned);
            if let Some(address) = again {
                self.address = address;
                return before;
            }
            before.push(line);
        }
    }

    /// The next line the listener says.
    fn hear(&mut self) -> String {
        let line = self
            .lines
            .recv_timeout(DEADLINE)
            .expect("the listener says more");
        self.said.push(line.clone());

        line
    }

    /// Everything the listener said up to now, waiting for nothing.
    pub(crate) fn said(&mut self) -> &[String] {
        self.said.extend(self.lines.try_iter());
        &self.said
    }
}
