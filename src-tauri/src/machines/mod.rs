//! Repositories on other machines.
//!
//! A repository command whose path names one is answered by the `trunk serve` on
//! that machine, which this Trunk starts over the user's `ssh` on the first such
//! command and keeps for the ones that follow
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).

mod connection;
mod deadline;
mod name;
#[cfg(unix)]
mod told_to_end;

use std::collections::{BTreeMap, HashMap};
use std::ops::Deref;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::ipc::{InvokeBody, InvokeResolver};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::asset::Asset;
use crate::watcher::RepoChanged;
use connection::{Connection, Reported, Started, Unreachable, rejection};
pub use deadline::{Deadline, GiveUp, OutOfGrace, Timed};
use name::Name;
#[cfg(unix)]
pub use told_to_end::leave_when_told_to_end;

/// The argument that names the repository a command acts on.
const PATH: &str = "path";

/// Every argument of a repository command that names a repository, as the window
/// writes it. A redo names the one its undo ran in beside the one it acts on.
pub const REPOSITORY_ARGUMENTS: [&str; 2] = [PATH, "expectedRepoPath"];

/// The command that opens a repository on the machine that serves it.
const OPENS: &str = "open_repo";

/// The command that says which refs a repository's graph leaves out.
const HIDES: &str = "set_ref_visibility";

/// The commands that close one there.
const CLOSES: [&str; 2] = ["close_repo", "force_close_repo"];

/// What a command answered on another machine: its value, or what it rejected with.
pub type Answer = Result<Value, Value>;

/// What the window is told about another machine, as an event of its own that
/// carries this.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Notice {
    /// A repository there changed, told as `repo-changed`.
    Repository(Change),
    /// The review store there was written, told as the `reviews-changed` that
    /// carries no repository, which every tab reads its reviews again for.
    Reviews,
    /// Whether the repositories the window has open on a machine can be reached,
    /// told as `machine-connection-changed`.
    Machine(Link),
}

/// Whether the repositories the window has open on a machine can be reached.
#[derive(Debug, Clone, Serialize)]
pub struct Link {
    machine: String,
    /// False while the window has repositories open there that no connection reaches.
    connected: bool,
    /// Why the last try at connecting failed, in the words the user is shown.
    /// `None` when the machine is not connected with no try made.
    reason: Option<String>,
}

/// A change in a repository on another machine, in the shape of the window's own
/// `repo-changed`.
#[derive(Debug, Clone, Serialize)]
pub struct Change {
    #[serde(flatten)]
    change: RepoChanged,
    /// The server that answered for the repository ended and this one took its place.
    /// A server numbers its graphs from its own start, so the window forgets the
    /// number of the graph it shows and reads again what it shows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    server_replaced: bool,
}

impl Notice {
    /// A change the repository's server reported.
    const fn of(change: RepoChanged) -> Self {
        Self::Repository(Change {
            change,
            server_replaced: false,
        })
    }

    /// The server of the repository at `path` on `machine` was replaced. Anything
    /// in it may have changed while it had none.
    fn server_replaced(machine: &str, path: &str) -> Self {
        Self::Repository(Change {
            change: RepoChanged::whole_repo(Name { machine, path }.to_string()),
            server_replaced: true,
        })
    }

    /// The window has repositories open on `machine` and no connection to them,
    /// with `why` the try at making one failed, when one was made.
    fn not_connected(machine: &str, why: Option<String>) -> Self {
        Self::Machine(Link {
            machine: machine.into(),
            connected: false,
            reason: why,
        })
    }

    /// `machine` is connected again, or the window closed the last repository it
    /// could not reach there.
    fn connected(machine: &str) -> Self {
        Self::Machine(Link {
            machine: machine.into(),
            connected: true,
            reason: None,
        })
    }
}

/// What a command for `machine` is rejected with while it is not connected. It is
/// rejected where it is made, so it waits for no `ssh`.
fn not_connected(machine: &str) -> Value {
    rejection(
        "machine_not_connected",
        &format!("Not connected to {machine}."),
    )
}

/// A repository command for another machine, with its path as that machine knows it.
#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    machine: String,
    command: String,
    arguments: Map<String, Value>,
}

impl Request {
    /// The request `command` makes when its path names a repository on another
    /// machine, with each argument that names that repository carrying its path
    /// there. `None` when the path names a repository on this machine.
    #[must_use]
    pub fn of(command: &str, payload: &InvokeBody) -> Option<Self> {
        let InvokeBody::Json(Value::Object(arguments)) = payload else {
            return None;
        };
        let named = arguments.get(PATH)?.as_str()?;
        let name = Name::parse(named)?;
        let mut arguments = arguments.clone();
        for argument in REPOSITORY_ARGUMENTS {
            if arguments.get(argument).and_then(Value::as_str) == Some(named) {
                arguments.insert(argument.into(), name.path.into());
            }
        }

        Some(Self {
            machine: name.machine.into(),
            command: command.into(),
            arguments,
        })
    }

    /// The repository it acts on, as a path on its machine.
    fn path(&self) -> &str {
        self.arguments[PATH]
            .as_str()
            .expect("a request is made with its path")
    }
}

/// A file the window asks for through the asset protocol, in a repository on
/// another machine.
#[derive(Debug, PartialEq, Eq)]
pub struct AssetRequest {
    machine: String,
    /// The repository the file is in, as a path on that machine.
    repo: String,
    /// The asset's URL with its repository named by its path on that machine.
    url: String,
    /// The type the bytes are served as. This Trunk decides it from the file's name
    /// as it does for a file here, and what the server calls them is not read.
    mime: &'static str,
}

impl AssetRequest {
    /// What the asset URL `url` asks for when it names a repository on another
    /// machine. `None` when it names one on this machine, or is no asset URL.
    #[must_use]
    pub fn of(url: &str) -> Option<Self> {
        let asset = Asset::parse(url).ok()?;
        let name = Name::parse(&asset.repo)?;
        let (machine, repo) = (name.machine.to_owned(), name.path.to_owned());
        let there = Asset {
            repo: repo.clone(),
            ..asset
        };

        Some(Self {
            machine,
            repo,
            url: there.url(),
            mime: there.mime(),
        })
    }
}

/// The two programs that reach another machine.
#[derive(Clone)]
pub struct Settings {
    /// What is run as `ssh`.
    ssh: String,
    /// The Trunk on the other machine, as a path there.
    server: String,
}

impl Settings {
    /// The programs `variable` names, `TRUNK_SSH` and `TRUNK_SERVER_BINARY`. `None`
    /// unless it names both, and a Trunk without them reaches no machine.
    pub fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Option<Self> {
        Some(Self {
            ssh: variable("TRUNK_SSH")?,
            server: variable("TRUNK_SERVER_BINARY")?,
        })
    }
}

/// The machines this Trunk has reached, each with one connection.
pub struct Machines {
    shared: Arc<Shared>,
}

/// What the threads that read the connections share with the commands.
struct Shared {
    settings: Option<Settings>,
    deadline: Deadline,
    /// Each `ssh` a try at connecting started, until it has ended.
    started: Arc<Started>,
    reached: Mutex<HashMap<String, Reached>>,
    /// Notified each time a try at connecting is over or has run out of grace,
    /// for whatever waited for it.
    tried: Condvar,
    /// How many tries at connecting began, which numbers the next one.
    tries: AtomicU64,
}

/// The machines reached, for as long as the lock on them is held.
type Locked<'a> = MutexGuard<'a, HashMap<String, Reached>>;

/// A machine's connection, and the repositories the window has opened there. A
/// server holds a repository only once it was asked to open it, and leaves out of
/// its graph only the refs it was told to hide, so the connection that replaces one
/// that ended opens them again and hides in each what the window hid.
#[derive(Default)]
struct Reached {
    /// The connection made last, which may have ended. `None` until a first one
    /// was made.
    last_connection: Option<Arc<Connection>>,
    open: Open,
    /// The connection ended with repositories open and none could be made in its
    /// place, or none was within the grace of the try at making one, and the window
    /// was told so. A request is rejected where it is made from then on, and once
    /// no try is under way only `Shared::reconnect` makes one. It holds until a
    /// server there sends its first message, which is before that server has
    /// opened the repositories and before the window is told the machine is
    /// connected.
    lost: bool,
    /// The connection was made with no request waiting for it, and the window has
    /// sent none on it since. When such a connection ends it is not made again at
    /// once, so a server that ends as soon as it starts is not started over and over
    /// with nothing between two starts.
    unused: bool,
    /// A try at connecting to the machine is under way. The lock on the machines
    /// is let go for as long as a try waits for `ssh`, so that a machine that does
    /// not answer holds up nothing for another, and this says meanwhile that the
    /// machine has no connection to hand out and that no second try is to be made.
    /// A request for a machine that is not connected is answered at once all the
    /// same, until the try has heard from a server there. Any other request for the
    /// machine waits for the try to be over, and so does the thread that read the
    /// machine's last connection.
    being_tried: bool,
    /// The number of the try under way, until a server has answered it. `None`
    /// while no try is under way.
    unanswered: Option<u64>,
}

/// A try at connecting to a machine, which is being tried until this is over. A
/// try that stops in a panic is over too, so nothing waits for ever for it. It
/// borrows nothing, so the thread that begins a try can leave it to another.
struct Try {
    shared: Arc<Shared>,
    machine: String,
    /// What tells this try from every other at its machine, for what times it.
    number: u64,
    /// Where the repositories open on the machine are kept.
    open: Open,
    /// Whether it was said to be over under a hold of the lock.
    over: bool,
}

impl Try {
    /// The try is over, said under the hold of the lock in which its caller kept
    /// what it made, so that nothing that waited for it finds the machine before
    /// that.
    fn ends_under(mut self, reached: &mut HashMap<String, Reached>) {
        self.end(reached);
        self.over = true;
    }

    fn end(&self, reached: &mut HashMap<String, Reached>) {
        if let Some(known) = reached.get_mut(&self.machine) {
            known.being_tried = false;
            known.unanswered = None;
        }
        self.shared.tried.notify_all();
    }
}

impl Drop for Try {
    fn drop(&mut self) {
        if self.over {
            return;
        }

        let mut reached = self
            .shared
            .reached
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.end(&mut reached);
    }
}

/// The repositories the window has open on one machine, as paths there, each with
/// what the window hid in it. The thread that reads a connection looks one up for
/// each change its server reports, so it has a lock of its own, which nothing holds
/// while it waits for a server.
type Open = Arc<Mutex<BTreeMap<String, Hidden>>>;

/// The arguments of the last command that hid refs in a repository. `None` while the
/// window has sent none since it opened it.
type Hidden = Option<Map<String, Value>>;

/// What the window is told through, for as long as the machines have not ended.
/// A connection that ends after that was ended by this Trunk, which says nothing of
/// its machine, and nothing tries to reach the machine again, so the window is told
/// nothing from then on.
#[derive(Clone)]
struct Tell(Arc<dyn Fn(Notice) + Send + Sync>);

impl Tell {
    /// Tells `tell` each notice until `started` has ended every `ssh`.
    fn until_ended(started: &Arc<Started>, tell: impl Fn(Notice) + Send + Sync + 'static) -> Self {
        let started = Arc::clone(started);

        Self(Arc::new(move |notice| {
            if !started.has_ended_all() {
                tell(notice);
            }
        }))
    }
}

impl Deref for Tell {
    type Target = dyn Fn(Notice) + Send + Sync;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

impl Machines {
    /// The machines `settings` reaches, with each try at connecting to one given
    /// up when `deadline` says it has had its time.
    #[must_use]
    pub fn new(settings: Option<Settings>, deadline: Deadline) -> Self {
        Self {
            shared: Arc::new(Shared {
                settings,
                deadline,
                started: Arc::default(),
                reached: Mutex::default(),
                tried: Condvar::new(),
                tries: AtomicU64::new(0),
            }),
        }
    }

    /// Send `request` to its machine and hand `answered` what comes back. The first
    /// request for a machine waits for `ssh` to connect to it, and a request made
    /// while another tries to connect to its machine waits for that try and is sent
    /// on the connection it makes. No request waits for a try at another machine.
    /// A connection this makes hands `tell` each change its server reports in a
    /// repository the window has open there, named as the window names it, and each
    /// write of the review store its server reports.
    ///
    /// A connection that ends with repositories open is made again at once, with no
    /// request, or for the request that finds it ended first. The one that replaces
    /// it hands `tell` a notice for each repository it opened again. A request for
    /// the machine waits for that try, the one that found the connection ended
    /// included, for no longer than the grace of a try. When the try outlasts its
    /// grace, or no connection can be made, `tell` is told the machine is not
    /// connected, and from then on a request for it is rejected where it is made,
    /// the ones that waited too, a try under way or not, until a server there
    /// answers a try, which `tell` is told as the machine being connected. Once a
    /// try has failed only `reconnect` makes another. A request that closes a
    /// repository there is answered where it is made instead, and once the window
    /// has none open there `tell` is told so and the next request connects as a
    /// first one does. A request that closes a repository the window has not open
    /// on its machine is answered where it is made too, connected or not, and
    /// makes no connection.
    ///
    /// # Panics
    ///
    /// Panics when a lock on the connections is poisoned.
    pub fn send(
        &self,
        request: Request,
        tell: impl Fn(Notice) + Send + Sync + 'static,
        answered: impl FnOnce(Answer) + Send + 'static,
    ) {
        let tell = self.until_ended(tell);

        match self.shared.route(&request, &tell) {
            Ok(Route::There(connection)) => {
                connection.send(&request.command, request.arguments, Box::new(answered));
            }
            Ok(Route::Here) => answered(Ok(Value::Null)),
            Err(refusal) => answered(Err(refusal)),
        }
    }

    /// The bytes `asset` asks its machine for, once they have all arrived, with the
    /// type to serve them as. It asks only for a file in a repository the window has
    /// open there, as a file here is read only from an open repository: an image a
    /// Markdown file names is an address its author chose, and no such address may
    /// start a connection to a machine the user never opened. Whether the
    /// repository is open is looked up once no try at the machine is under way that
    /// a request waits for. For that repository it then makes a connection as
    /// `send` does, and tells `tell` the same.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when the window has no such repository open, and what a
    /// command is rejected with when the machine cannot be reached, when its server
    /// cannot read the file, and when the connection ends first.
    ///
    /// # Panics
    ///
    /// Panics when a lock on the connections is poisoned.
    pub fn asset(
        &self,
        asset: &AssetRequest,
        tell: impl Fn(Notice) + Send + Sync + 'static,
    ) -> Result<(Vec<u8>, &'static str), Value> {
        let tell = self.until_ended(tell);
        let connection = self
            .shared
            .connection_to_the_open_repository_of(asset, &tell)?;
        let (answered, arrived) = mpsc::channel();
        connection.request_asset(
            &asset.url,
            Box::new(move |bytes| {
                let _ = answered.send(bytes);
            }),
        );
        let bytes = arrived
            .recv()
            .expect("a connection answers or rejects every request")?;

        Ok((bytes, asset.mime))
    }

    /// Try once more to connect to `machine`, which `tell` was told is not
    /// connected, and hand `tell` how that went: the notices of a new connection and
    /// that the machine is connected, or that it still is not, with why this try
    /// failed. It waits for `ssh`, until the try is given up at the latest. When
    /// a try at the machine is under way already, that one is the try asked for:
    /// this returns at once, and how the try goes is told to whatever began it. Any
    /// other machine is left as it is.
    ///
    /// # Panics
    ///
    /// Panics when a lock on the connections is poisoned.
    pub fn reconnect(&self, machine: &str, tell: impl Fn(Notice) + Send + Sync + 'static) {
        self.shared.reconnect(machine, &self.until_ended(tell));
    }

    /// End every `ssh` this Trunk started, with whatever each started, and start
    /// none from now on. A try at connecting made after this fails saying Trunk
    /// is quitting, and nothing is told from then on. For when the app quits: an
    /// `ssh` that still waits to connect reads no input, so it does not notice that
    /// this Trunk has gone.
    ///
    /// # Panics
    ///
    /// Panics when the lock on what was started is poisoned.
    pub fn end(&self) {
        self.shared.started.end_all();
    }

    /// What `tell` is told through.
    fn until_ended(&self, tell: impl Fn(Notice) + Send + Sync + 'static) -> Tell {
        Tell::until_ended(&self.shared.started, tell)
    }
}

/// Where a request is answered.
enum Route {
    /// On its machine, over this connection.
    There(Arc<Connection>),
    /// Where it is made, with nothing: it closes a repository no server holds, on a
    /// machine that is not connected or where the window has it not open.
    Here,
}

impl Reached {
    /// Whether a request for the machine waits before it is answered: a try at
    /// connecting is under way that may yet hand the request a connection, since
    /// the machine was connected until now or its server has answered the try.
    const fn keeps_a_request(&self) -> bool {
        self.being_tried && !self.lost
    }

    /// Whether one more try at connecting is made when the window asks for one:
    /// the machine is not connected, and no try is under way already.
    const fn may_be_tried_again(&self) -> bool {
        self.lost && !self.being_tried
    }

    /// Whether the try numbered `number` is one the window waits for without
    /// having heard of it: no server has answered it, the window has repositories
    /// open on the machine, and it was not told the machine is not connected. The
    /// first try at a machine is none, since nothing is open there until it is over.
    fn is_kept_waiting_by(&self, number: u64) -> bool {
        self.unanswered == Some(number) && !self.lost && !self.open.lock().unwrap().is_empty()
    }

    /// Whether its connection ended with repositories open, which is when one is
    /// made in its place with no request.
    fn ended_with_repositories_open(&self) -> bool {
        self.connection().is_none() && !self.open.lock().unwrap().is_empty()
    }

    /// The connection a request is sent on. `None` when none was made yet and when
    /// the last one has ended.
    fn connection(&self) -> Option<Arc<Connection>> {
        self.last_connection
            .clone()
            .filter(|connection| !connection.has_ended())
    }
}

impl Shared {
    /// Where `request` is answered, having kept what it tells its server before any
    /// other request can find the connection. Whether its machine can be reached is
    /// found and the request kept under one hold of the lock, so a repository closed
    /// while its machine is not connected is closed here whichever of the two came
    /// first. No connection is made to close a repository the window has not open.
    fn route(self: &Arc<Self>, request: &Request, tell: &Tell) -> Result<Route, Value> {
        let mut reached = self.once_no_try_keeps_a_request(&request.machine);
        if closes_what_is_not_open(&reached, request) {
            return Ok(Route::Here);
        }

        let connection;
        (reached, connection) = self.connected(reached, &request.machine, tell);
        let route = match connection {
            Ok(connection) => {
                let known = with_a_connection(&mut reached, &request.machine);
                known.unused = false;
                keep(&known.open, request);
                Route::There(connection)
            }
            Err(refusal) => {
                if !closes_what_cannot_be_reached(&mut reached, request, tell) {
                    return Err(refusal);
                }
                Route::Here
            }
        };
        drop(reached);

        Ok(route)
    }

    /// The connection `asset` is asked for on, or `not_open` when the window has not
    /// the repository it reads from open on its machine. A try at the machine is
    /// waited for first, and whether the repository is open is looked up and the
    /// connection made under the one hold of the lock that follows, so no close in
    /// between has a connection made for a repository that is open no longer.
    fn connection_to_the_open_repository_of(
        self: &Arc<Self>,
        asset: &AssetRequest,
        tell: &Tell,
    ) -> Result<Arc<Connection>, Value> {
        let mut reached = self.once_no_try_keeps_a_request(&asset.machine);
        let is_open = reached
            .get(&asset.machine)
            .is_some_and(|known| known.open.lock().unwrap().contains_key(&asset.repo));
        if !is_open {
            let (machine, path) = (&asset.machine, &asset.repo);
            let name = Name { machine, path };
            return Err(rejection(
                "not_open",
                &format!("Repository not open: {name}"),
            ));
        }

        let connection;
        (reached, connection) = self.connected(reached, &asset.machine, tell);
        let connection = connection?;
        with_a_connection(&mut reached, &asset.machine).unused = false;
        drop(reached);

        Ok(connection)
    }

    /// The lock on the machines, taken once no try at `machine` is under way that a
    /// request for it waits for.
    fn once_no_try_keeps_a_request(&self, machine: &str) -> Locked<'_> {
        self.tried
            .wait_while(self.reached.lock().unwrap(), |reached| {
                reached.get(machine).is_some_and(Reached::keeps_a_request)
            })
            .unwrap()
    }

    /// The connection of `machine`, made first when it has none or its last one
    /// ended, and the lock on the machines as it is held once that is known. The
    /// caller took it with `once_no_try_keeps_a_request` and holds it until it has
    /// kept what it needs, so no other request finds the connection before that. A
    /// machine with nothing open that no connection is made to is forgotten, since
    /// nothing is known of it that the next request needs.
    fn connected<'a>(
        self: &'a Arc<Self>,
        mut reached: Locked<'a>,
        machine: &str,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Value>) {
        let Some(settings) = &self.settings else {
            let unavailable = rejection(
                "machines_unavailable",
                "This Trunk does not open repositories on other machines yet.",
            );
            return (reached, Err(unavailable));
        };

        let known = reached.entry(machine.to_owned()).or_default();
        if known.lost {
            return (reached, Err(not_connected(machine)));
        }

        if let Some(connection) = known.connection() {
            return (reached, Ok(connection));
        }

        if known.ended_with_repositories_open() {
            return self.remade_apart(reached, settings, machine, tell);
        }

        let made;
        (reached, made) = self.attempt(reached, settings, machine, tell);
        let made = made.map_err(|unreachable| {
            rejection(
                "machine_unreachable",
                &format!("Could not connect to {machine}: {unreachable}"),
            )
        });
        if made.is_err() {
            reached.remove(machine);
        }

        (reached, made)
    }

    /// The connection made in place of the one of `machine` that ended, and the
    /// lock on the machines as it is held once that is known. The try is made on a
    /// thread of its own and waited for here as any request for the machine waits
    /// for one. So the request that finds the connection ended first is rejected
    /// with the rest when the try outlasts its grace, where one that made the try
    /// itself would wait for as long as the try went on.
    fn remade_apart<'a>(
        self: &'a Arc<Self>,
        mut reached: Locked<'a>,
        settings: &Settings,
        machine: &str,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Value>) {
        let trying = self.begins_a_try(&mut reached, machine);
        drop(reached);
        let (shared, settings, told) = (Arc::clone(self), settings.clone(), tell.clone());
        std::thread::Builder::new()
            .name("machine-remake".into())
            .spawn(move || shared.remakes(trying, &settings, &told))
            .expect("start the thread that connects again");

        let reached = self.once_no_try_keeps_a_request(machine);
        let made = reached
            .get(machine)
            .and_then(Reached::connection)
            .ok_or_else(|| not_connected(machine));

        (reached, made)
    }

    /// Make the connection of `machine` again at once after it ended, for the
    /// repositories the window has open there. A machine that has none open waits
    /// for its next request, one whose connection ended unused is not connected, and
    /// one a request found ended first was already seen to by that request, whose
    /// try is waited for.
    fn replace(self: &Arc<Self>, machine: &str, tell: &Tell) {
        let mut reached = self
            .tried
            .wait_while(self.reached.lock().unwrap(), |reached| {
                reached.get(machine).is_some_and(|known| known.being_tried)
            })
            .unwrap();
        let (Some(settings), Some(known)) = (&self.settings, reached.get_mut(machine)) else {
            return;
        };
        if known.lost || !known.ended_with_repositories_open() {
            return;
        }
        if known.unused {
            known.lost = true;
            tell(Notice::not_connected(machine, None));
            return;
        }

        self.remake(reached, settings, machine, tell);
    }

    /// Try once more to connect to `machine`, which is not connected. A try already
    /// under way is the one this asks for.
    fn reconnect(self: &Arc<Self>, machine: &str, tell: &Tell) {
        let reached = self.reached.lock().unwrap();
        let (Some(settings), Some(known)) = (&self.settings, reached.get(machine)) else {
            return;
        };
        if !known.may_be_tried_again() {
            return;
        }

        self.remake(reached, settings, machine, tell);
    }

    /// Make a connection to `machine` in place of the one that ended, for the
    /// repositories open there. It is made with no request waiting to be sent on
    /// it. When none was made the machine is not connected from then on, and `tell`
    /// is told so with why the try failed. A machine the window closed its last
    /// repository on while it was tried is forgotten instead, as the close would
    /// have forgotten it.
    fn remake(
        self: &Arc<Self>,
        mut reached: Locked<'_>,
        settings: &Settings,
        machine: &str,
        tell: &Tell,
    ) {
        let trying = self.begins_a_try(&mut reached, machine);
        drop(reached);

        self.remakes(trying, settings, tell);
    }

    /// What `remake` does once its try has begun, which is all of it that waits
    /// for `ssh`.
    fn remakes(self: &Arc<Self>, trying: Try, settings: &Settings, tell: &Tell) {
        let machine = trying.machine.clone();
        let (mut reached, made) = self.makes(trying, settings, tell);
        let known = reached
            .get_mut(&machine)
            .expect("a machine stays known while it is tried");

        match made {
            Ok(_) => known.unused = true,
            Err(_) if known.open.lock().unwrap().is_empty() => {
                reached.remove(&machine);
                tell(Notice::connected(&machine));
            }
            Err(unreachable) => {
                known.lost = true;
                tell(Notice::not_connected(
                    &machine,
                    Some(unreachable.to_string()),
                ));
            }
        }
    }

    /// Try once to connect to `machine`, which is known, and keep the connection
    /// when one is made. The lock on the machines is let go while `ssh` is waited
    /// for and taken again before this returns, and the machine is being tried
    /// between the two.
    fn attempt<'a>(
        self: &'a Arc<Self>,
        mut reached: Locked<'a>,
        settings: &Settings,
        machine: &str,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Unreachable>) {
        let trying = self.begins_a_try(&mut reached, machine);
        drop(reached);

        self.makes(trying, settings, tell)
    }

    /// A try at `machine`, which is known, begins under the hold of the lock that
    /// `reached` is.
    fn begins_a_try(
        self: &Arc<Self>,
        reached: &mut HashMap<String, Reached>,
        machine: &str,
    ) -> Try {
        let known = reached
            .get_mut(machine)
            .expect("a machine is known before it is tried");
        let number = self.tries.fetch_add(1, Ordering::Relaxed);
        known.being_tried = true;
        known.unanswered = Some(number);

        Try {
            shared: Arc::clone(self),
            machine: machine.to_owned(),
            number,
            open: Arc::clone(&known.open),
            over: false,
        }
    }

    /// What `attempt` does once its try has begun: wait for `ssh` with the lock on
    /// the machines let go, then keep the connection when one was made and end
    /// the try under one hold of the lock, which is returned.
    fn makes<'a>(
        self: &'a Arc<Self>,
        trying: Try,
        settings: &Settings,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Unreachable>) {
        let made = self.connect(settings, &trying, tell).map(Arc::new);

        let mut reached = self.reached.lock().unwrap();
        if let Ok(connection) = &made {
            reached
                .get_mut(&trying.machine)
                .expect("a machine stays known while it is tried")
                .last_connection = Some(Arc::clone(connection));
        }
        trying.ends_under(&mut reached);

        (reached, made)
    }

    /// The try numbered `number` at `machine` has gone on for longer than goes
    /// unsaid. When it keeps the window waiting, the machine is not connected from
    /// now on, as after a try that failed: `tell` is told so, with no reason since
    /// the try may yet be answered, and each request that waited for the try is
    /// rejected. All under one hold of the lock, so no request made once the
    /// window was told waits. A try that is over, or that a server has answered,
    /// is none that keeps the window waiting.
    fn out_of_grace(&self, machine: &str, number: u64, tell: &Tell) {
        let mut reached = self.reached.lock().unwrap();
        let Some(known) = reached.get_mut(machine) else {
            return;
        };
        if !known.is_kept_waiting_by(number) {
            return;
        }

        known.lost = true;
        tell(Notice::not_connected(machine, None));
        drop(reached);
        self.tried.notify_all();
    }

    /// A new connection to the machine of `trying` that has opened each repository
    /// the window has open there and told `tell` its server was replaced, and that
    /// the machine is connected when `tell` was told it is not. When it ends it is
    /// made again, by its own thread, so a tab hears of a machine it can no longer
    /// reach with no request. The deadline says when the try is out of grace, and
    /// the try is given up when the deadline says it has had its time.
    fn connect(
        self: &Arc<Self>,
        settings: &Settings,
        trying: &Try,
        tell: &Tell,
    ) -> Result<Connection, Unreachable> {
        let machine = trying.machine.as_str();
        let named = machine.to_owned();
        let watched = Arc::clone(&trying.open);
        let relay = tell.clone();
        let reported = move |reported| match reported {
            Reported::Change(change) => {
                if let Some(change) = as_the_window_names_it(&named, &watched, change) {
                    relay(Notice::of(change));
                }
            }
            Reported::ReviewsWritten => relay(Notice::Reviews),
        };
        let (shared, lost, told) = (Arc::clone(self), machine.to_owned(), tell.clone());
        let ended = move || shared.replace(&lost, &told);
        let (shared, waited_for, told) = (Arc::clone(self), machine.to_owned(), tell.clone());
        let number = trying.number;
        let out_of_grace = move || shared.out_of_grace(&waited_for, number, &told);

        let connection = Connection::start(
            settings,
            machine,
            &self.started,
            &self.deadline,
            Box::new(out_of_grace),
            reported,
            ended,
        )?;
        let (opened, was_not_connected) = self.open_where_a_server_answered(machine);
        let replaces_a_server = !opened.is_empty();
        for (path, hidden) in opened {
            reopen(&connection, &path, hidden);
            tell(Notice::server_replaced(machine, &path));
        }
        if replaces_a_server {
            tell(Notice::Reviews);
        }
        if was_not_connected {
            tell(Notice::connected(machine));
        }

        Ok(connection)
    }

    /// The repositories the window has open on `machine`, whose new server has just
    /// sent its first message, and whether the window was told the machine is not
    /// connected. From this hold of the lock on, the machine is no longer one that
    /// is not connected, so a request for it waits for the try to be over and is
    /// sent on the new connection: a command the window makes when it hears a
    /// server was replaced is not rejected, and a repository closed after this,
    /// which the new server is asked to open, is closed there. One closed before
    /// this is not among those returned. The try is out of grace too late to say
    /// anything from here on.
    fn open_where_a_server_answered(&self, machine: &str) -> (BTreeMap<String, Hidden>, bool) {
        let mut reached = self.reached.lock().unwrap();
        let known = reached
            .get_mut(machine)
            .expect("a machine stays known while it is tried");
        let was_not_connected = std::mem::take(&mut known.lost);
        known.unanswered = None;
        let open = known.open.lock().unwrap().clone();
        drop(reached);

        (open, was_not_connected)
    }
}

/// What is known of `machine`, which a connection was just made to or found for
/// under the hold of the lock that `reached` is.
fn with_a_connection<'a>(
    reached: &'a mut HashMap<String, Reached>,
    machine: &str,
) -> &'a mut Reached {
    reached
        .get_mut(machine)
        .expect("a machine with a connection is known")
}

/// Whether `request` closes a repository the window has not open on its machine
/// among `reached`. No server was asked to open it, or the one that was has been
/// asked to close it, so it is answered here: a connection made for it would only
/// be told to close what it does not hold, and a machine that never answers would
/// keep the window waiting for that.
fn closes_what_is_not_open(reached: &HashMap<String, Reached>, request: &Request) -> bool {
    let is_open = reached
        .get(&request.machine)
        .is_some_and(|known| known.open.lock().unwrap().contains_key(request.path()));

    CLOSES.contains(&request.command.as_str()) && !is_open
}

/// Whether `request` closes a repository on a machine among `reached` that is not
/// connected, which closes it here: no server holds it, and the connection made next
/// must not open it again. The machine is forgotten with its last repository, since
/// nothing then waits for it, unless it is being tried: the try forgets it then, when
/// it is over.
fn closes_what_cannot_be_reached(
    reached: &mut HashMap<String, Reached>,
    request: &Request,
    tell: &Tell,
) -> bool {
    let Some(known) = reached.get(&request.machine) else {
        return false;
    };
    if !known.lost || !CLOSES.contains(&request.command.as_str()) {
        return false;
    }

    keep(&known.open, request);
    if !known.being_tried && known.open.lock().unwrap().is_empty() {
        reached.remove(&request.machine);
        tell(Notice::connected(&request.machine));
    }

    true
}

/// Keep what `request` tells its server that the server replacing it has to be told
/// again. A server keeps the refs hidden in a repository it is asked to open twice,
/// and forgets them when it closes it.
fn keep(open: &Open, request: &Request) {
    let mut open = open.lock().unwrap();
    let path = request.path();

    if request.command == OPENS {
        open.entry(path.into()).or_default();
    }
    if request.command == HIDES
        && let Some(hidden) = open.get_mut(path)
    {
        *hidden = Some(request.arguments.clone());
    }
    if CLOSES.contains(&request.command.as_str()) {
        open.remove(path);
    }
}

/// `change` with its repository named the way the window names it on `machine`.
/// `None` for a change in a repository the window has not open there, which no tab
/// is waiting to hear.
fn as_the_window_names_it(machine: &str, open: &Open, change: RepoChanged) -> Option<RepoChanged> {
    if !open.lock().unwrap().contains_key(&change.repo) {
        return None;
    }

    let repo = Name {
        machine,
        path: &change.repo,
    }
    .to_string();
    Some(RepoChanged { repo, ..change })
}

/// Open the repository at `path` on a new connection, then hide in it the refs
/// `hidden` names. A repository that no longer opens is left to the command that
/// needed it, which fails saying so.
fn reopen(connection: &Connection, path: &str, hidden: Hidden) {
    ask(
        connection,
        OPENS,
        Map::from_iter([(PATH.into(), path.into())]),
    );
    if let Some(arguments) = hidden {
        ask(connection, HIDES, arguments);
    }
}

/// Send `command` and wait for its answer, whatever it is: a server runs its commands
/// at once, so one sent before the answer could find this one not yet done.
fn ask(connection: &Connection, command: &str, arguments: Map<String, Value>) {
    let (answered, answers) = mpsc::channel();

    connection.send(
        command,
        arguments,
        Box::new(move |answer| {
            let _ = answered.send(answer);
        }),
    );

    let _ = answers.recv();
}

/// Answer `resolver` with what `request` answers on its machine. It runs on the
/// blocking pool, so the thread that delivered the command never waits for `ssh`.
///
/// What the machines tell the window on the way is emitted as this Trunk's own
/// events, so the tab hears a change there as it hears one here.
pub fn forward<R: Runtime>(app: AppHandle<R>, request: Request, resolver: InvokeResolver<R>) {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Machines>()
            .send(request, telling(&app), move |answer| match answer {
                Ok(value) => resolver.resolve(value),
                Err(error) => resolver.reject(error),
            });
    });
}

/// Try once more to connect to `machine`, which the window was told is not connected.
/// The window hears how that went as `machine-connection-changed`. It runs on the
/// blocking pool, since it waits for `ssh`.
///
/// # Errors
///
/// Returns why when the try could not be run to its end.
#[tauri::command]
pub async fn reconnect_machine<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
    machine: String,
) -> Result<(), String> {
    activity
        .spawn_blocking(move || {
            app.state::<Machines>().reconnect(&machine, telling(&app));
        })
        .await
        .map_err(|_| "Connecting to the machine stopped unexpectedly".into())
}

/// End every `ssh` the app started to reach another machine, as `Machines::end`
/// does. The app calls it as it exits.
pub fn leave<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Machines>().end();
}

/// The bytes the asset URL `url` names on another machine, and their type.
///
/// The server there reads them. `None` when the URL names a repository on this
/// machine. It waits for the bytes, so it is called off the thread that delivered
/// the request.
///
/// # Errors
///
/// Returns what `Machines::asset` does.
pub fn asset<R: Runtime>(
    app: &AppHandle<R>,
    url: &str,
) -> Option<Result<(Vec<u8>, &'static str), Value>> {
    let asset = AssetRequest::of(url)?;

    Some(app.state::<Machines>().asset(&asset, telling(app)))
}

/// What tells the window of `app` each thing the machines have to say about a
/// repository it has open there.
fn telling<R: Runtime>(app: &AppHandle<R>) -> impl Fn(Notice) + Send + Sync + 'static {
    let window = app.clone();

    move |notice| {
        let _ = match notice {
            Notice::Repository(_) => window.emit("repo-changed", notice),
            Notice::Reviews => window.emit("reviews-changed", notice),
            Notice::Machine(_) => window.emit("machine-connection-changed", notice),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request(arguments: Value) -> Option<Request> {
        Request::of("get_status", &InvokeBody::Json(arguments))
    }

    #[test]
    fn an_asset_on_another_machine_is_asked_for_by_its_path_on_that_machine() {
        let asset = AssetRequest::of(
            "trunk-asset://asset/?repo=ssh%3A%2F%2Fdelta%2FUsers%2Fada%2Fmy%20repo&rev=index&path=img%2Fa%20b.png&v=7",
        );

        assert_eq!(
            asset,
            Some(AssetRequest {
                machine: "delta".into(),
                repo: "/Users/ada/my repo".into(),
                url: "trunk-asset://asset/?repo=%2FUsers%2Fada%2Fmy%20repo&rev=index&path=img%2Fa%20b.png"
                    .into(),
                mime: "image/png",
            })
        );
    }

    #[test]
    fn an_asset_is_served_as_its_name_says_whatever_it_is() {
        let asset = AssetRequest::of(
            "trunk-asset://asset/?repo=ssh%3A%2F%2Fdelta%2Fr&rev=head&path=page.html",
        );

        assert_eq!(
            asset.map(|asset| asset.mime),
            Some("application/octet-stream")
        );
    }

    #[test]
    fn an_asset_on_this_machine_is_asked_of_no_machine() {
        assert_eq!(
            AssetRequest::of("trunk-asset://asset/?repo=%2Fr&rev=head&path=a.png"),
            None
        );
    }

    #[test]
    fn a_command_for_another_machine_carries_the_path_on_that_machine() {
        let request = request(json!({ "path": "ssh://delta/Users/ada/trunk", "limit": 5 }));

        assert_eq!(
            request,
            Some(Request {
                machine: "delta".into(),
                command: "get_status".into(),
                arguments: json!({ "path": "/Users/ada/trunk", "limit": 5 })
                    .as_object()
                    .unwrap()
                    .clone(),
            })
        );
    }

    fn redo(expected: &str) -> Request {
        let arguments = json!({
            "path": "ssh://delta/Users/ada/trunk",
            "expectedRepoPath": expected,
        });

        Request::of("redo_commit", &InvokeBody::Json(arguments)).unwrap()
    }

    #[test]
    fn a_redo_for_the_repository_its_undo_ran_in_expects_the_path_on_that_machine() {
        let request = redo("ssh://delta/Users/ada/trunk");

        assert_eq!(request.arguments["expectedRepoPath"], "/Users/ada/trunk");
    }

    #[test]
    fn a_redo_whose_undo_ran_on_a_third_machine_still_expects_that_one() {
        let request = redo("ssh://gamma/Users/ada/trunk");

        assert_eq!(
            request.arguments["expectedRepoPath"],
            "ssh://gamma/Users/ada/trunk"
        );
    }

    /// What `ssh` writes when the machine it was asked for does not answer.
    const SSH_GAVE_UP: &str = "ssh: connect to host delta port 22: Operation timed out";

    /// `delta` while it does not answer. Its `ssh` is a script that adds a line to
    /// `tries` each time it is run.
    struct DeltaNotAnswering {
        machines: Machines,
        tries: std::path::PathBuf,
        told: Arc<Mutex<Vec<Value>>>,
        _directory: tempfile::TempDir,
    }

    impl DeltaNotAnswering {
        /// With `/repository` open on it, between the end of its connection and
        /// what is done about that.
        fn just_ended() -> Self {
            let delta = Self::never_reached();
            delta.machines.shared.reached.lock().unwrap().insert(
                "delta".into(),
                Reached {
                    last_connection: Some(Arc::new(Connection::ended())),
                    open: open(&["/repository"]),
                    ..Reached::default()
                },
            );

            delta
        }

        fn never_reached() -> Self {
            use std::os::unix::fs::PermissionsExt;

            let directory = tempfile::TempDir::new().unwrap();
            let tries = directory.path().join("tries");
            let ssh = directory.path().join("ssh");
            let script = format!(
                "#!/bin/sh\necho tried >>'{}'\necho '{SSH_GAVE_UP}' >&2\nexit 255\n",
                tries.display()
            );
            std::fs::write(&ssh, script).unwrap();
            std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
            let settings = Settings {
                ssh: ssh.to_str().unwrap().into(),
                server: "trunk".into(),
            };

            Self {
                machines: Machines::new(Some(settings), Deadline::told_by(drop)),
                tries,
                told: Arc::default(),
                _directory: directory,
            }
        }

        fn telling(&self) -> impl Fn(Notice) + Send + Sync + 'static {
            let told = Arc::clone(&self.told);

            move |notice| {
                told.lock()
                    .unwrap()
                    .push(serde_json::to_value(notice).unwrap());
            }
        }

        /// What `command` answers for `/repository`.
        fn answer(&self, command: &str) -> Answer {
            let arguments = json!({ "path": "ssh://delta/repository" });
            let request = Request::of(command, &InvokeBody::Json(arguments)).unwrap();
            let (answered, answers) = mpsc::channel();

            self.machines.send(request, self.telling(), move |answer| {
                answered.send(answer).unwrap();
            });

            answers.recv().unwrap()
        }

        /// The thread that read the connection gets to what it does at its end.
        fn its_end_is_acted_on(&self) {
            let tell = self.machines.until_ended(self.telling());
            self.machines.shared.replace("delta", &tell);
        }

        fn told(&self) -> Vec<Value> {
            self.told.lock().unwrap().clone()
        }

        fn tries(&self) -> usize {
            std::fs::read_to_string(&self.tries)
                .unwrap_or_default()
                .lines()
                .count()
        }
    }

    fn told_not_connected() -> Value {
        json!({ "machine": "delta", "connected": false, "reason": SSH_GAVE_UP })
    }

    #[test]
    #[cfg(unix)]
    fn a_command_made_before_its_ended_connection_is_acted_on_is_rejected_as_not_connected() {
        let delta = DeltaNotAnswering::just_ended();

        let answer = delta.answer("get_status");

        assert_eq!(answer, Err(not_connected("delta")));
        assert_eq!(delta.told(), [told_not_connected()]);
    }

    #[test]
    #[cfg(unix)]
    fn a_connection_a_command_found_ended_is_tried_once_for_both() {
        let delta = DeltaNotAnswering::just_ended();
        delta.answer("get_status").unwrap_err();

        delta.its_end_is_acted_on();

        assert_eq!(delta.tries(), 1);
        assert_eq!(delta.told(), [told_not_connected()]);
    }

    #[test]
    #[cfg(unix)]
    fn a_repository_closed_before_its_ended_connection_is_acted_on_is_closed() {
        let delta = DeltaNotAnswering::just_ended();

        let answer = delta.answer("close_repo");

        assert_eq!(answer, Ok(Value::Null));
        assert_eq!(
            delta.told(),
            [
                told_not_connected(),
                json!({ "machine": "delta", "connected": true, "reason": null })
            ]
        );
    }

    #[test]
    #[cfg(unix)]
    fn a_machine_whose_first_try_fails_is_not_kept() {
        let delta = DeltaNotAnswering::never_reached();

        delta.answer("get_status").unwrap_err();

        assert!(delta.machines.shared.reached.lock().unwrap().is_empty());
    }

    fn open(paths: &[&str]) -> Open {
        let paths = paths
            .iter()
            .map(|path| ((*path).to_owned(), None))
            .collect();

        Arc::new(Mutex::new(paths))
    }

    #[test]
    fn a_change_in_an_open_repository_names_it_as_the_window_does() {
        let open = open(&["/Users/ada/trunk"]);
        let reported = RepoChanged {
            paths: vec!["a.txt".into()],
            ..RepoChanged::whole_repo("/Users/ada/trunk")
        };

        let relayed = as_the_window_names_it("delta", &open, reported.clone());

        assert_eq!(
            relayed,
            Some(RepoChanged {
                repo: "ssh://delta/Users/ada/trunk".into(),
                ..reported
            })
        );
    }

    #[test]
    fn a_change_in_a_repository_the_window_has_not_open_there_is_dropped() {
        let open = open(&["/Users/ada/trunk"]);
        let reported = RepoChanged::whole_repo("/Users/ada/other");

        assert_eq!(as_the_window_names_it("delta", &open, reported), None);
    }

    #[test]
    fn a_change_a_server_reported_reaches_the_window_as_the_watcher_writes_it() {
        let reported = RepoChanged {
            paths: vec!["a.txt".into()],
            ..RepoChanged::whole_repo("ssh://delta/Users/ada/trunk")
        };

        let told = serde_json::to_value(Notice::of(reported.clone())).unwrap();

        assert_eq!(told, serde_json::to_value(reported).unwrap());
    }

    #[test]
    fn a_command_for_a_path_on_this_machine_is_no_request() {
        assert_eq!(request(json!({ "path": "/Users/ada/trunk" })), None);
    }

    #[test]
    fn a_trunk_given_no_ssh_program_reaches_no_machine() {
        let only_the_server = |variable: &str| (variable != "TRUNK_SSH").then(|| "trunk".into());
        let machines = Machines::new(
            Settings::from_environment(only_the_server),
            Deadline::told_by(drop),
        );
        let (answered, answers) = std::sync::mpsc::channel();

        machines.send(
            request(json!({ "path": "ssh://delta/Users/ada/trunk" })).unwrap(),
            |_| {},
            move |answer| answered.send(answer).unwrap(),
        );

        assert_eq!(
            answers.recv().unwrap(),
            Err(rejection(
                "machines_unavailable",
                "This Trunk does not open repositories on other machines yet."
            ))
        );
    }
}
