//! Repositories on other machines.
//!
//! A repository command whose path names one is answered by the `trunk serve` on
//! that machine, which this Trunk starts over the user's `ssh` on the first such
//! command and keeps for the ones that follow
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).

mod connection;
mod name;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, mpsc};

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::ipc::{InvokeBody, InvokeResolver};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::commands::markdown::{Asset, asset_prefix};
use crate::watcher::RepoChanged;
use connection::{Connection, rejection};
use name::Name;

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

/// What the window is told about a repository on another machine, as its own
/// `repo-changed`.
#[derive(Debug, Clone, Serialize)]
pub struct Notice {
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
        Self {
            change,
            server_replaced: false,
        }
    }

    /// The server of the repository at `path` on `machine` was replaced. Anything
    /// in it may have changed while it had none.
    fn server_replaced(machine: &str, path: &str) -> Self {
        Self {
            change: RepoChanged::whole_repo(Name { machine, path }.to_string()),
            server_replaced: true,
        }
    }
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

    /// How an asset URL names the repository it acts on.
    fn asset_names(&self) -> AssetNames {
        let path = self.path();
        let machine = &self.machine;

        AssetNames {
            there: asset_prefix(path),
            here: asset_prefix(&Name { machine, path }.to_string()),
        }
    }
}

/// How the URL of an asset in one repository begins. A server that renders a
/// Markdown file writes each image the file refers to as an asset URL, and names
/// the repository by its path there. The window asks this Trunk for each, and this
/// Trunk has to read the machine out of it.
struct AssetNames {
    /// As the repository's server writes it.
    there: String,
    /// As the window writes it.
    here: String,
}

impl AssetNames {
    /// `answer` with each asset URL its server wrote for the repository naming it
    /// as the window does. A URL is matched from its start to the end of the
    /// repository's name, so no other mention of the path changes.
    fn in_the_windows_words(&self, answer: Value) -> Value {
        match answer {
            Value::String(text) if text.contains(&self.there) => {
                Value::String(text.replace(&self.there, &self.here))
            }
            Value::Array(items) => items
                .into_iter()
                .map(|item| self.in_the_windows_words(item))
                .collect(),
            Value::Object(fields) => fields
                .into_iter()
                .map(|(field, value)| (field, self.in_the_windows_words(value)))
                .collect(),
            other => other,
        }
    }
}

/// A file the window asks for through the asset protocol, in a repository on
/// another machine.
#[derive(Debug, PartialEq, Eq)]
pub struct Fetch {
    machine: String,
    /// The repository the file is in, as a path on that machine.
    repo: String,
    /// The asset's URL with its repository named by its path on that machine.
    url: String,
    /// The type the bytes are served as. This Trunk decides it from the file's name
    /// as it does for a file here, and what the server calls them is not read.
    mime: &'static str,
}

impl Fetch {
    /// The fetch the asset URL `url` asks for when it names a repository on another
    /// machine. `None` when it names one on this machine, or is no asset URL.
    #[must_use]
    pub fn of(url: &str) -> Option<Self> {
        let asset = Asset::parse(url).ok()?;
        let name = Name::parse(&asset.repo)?;

        Some(Self {
            machine: name.machine.into(),
            repo: name.path.into(),
            url: asset.url_in(name.path),
            mime: asset.mime(),
        })
    }
}

/// The two programs that reach another machine.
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
    settings: Option<Settings>,
    reached: Mutex<HashMap<String, Reached>>,
}

/// A machine's connection, and the repositories the window has opened there. A
/// server holds a repository only once it was asked to open it, and leaves out of
/// its graph only the refs it was told to hide, so the connection that replaces one
/// that ended opens them again and hides in each what the window hid.
struct Reached {
    connection: Arc<Connection>,
    open: Open,
}

/// The repositories the window has open on one machine, as paths there, each with
/// what the window hid in it. The thread that reads a connection looks one up for
/// each change its server reports, so it has a lock of its own, which nothing holds
/// while it waits for a server.
type Open = Arc<Mutex<BTreeMap<String, Hidden>>>;

/// The arguments of the last command that hid refs in a repository. `None` while the
/// window has sent none since it opened it.
type Hidden = Option<Map<String, Value>>;

impl Machines {
    #[must_use]
    pub fn new(settings: Option<Settings>) -> Self {
        Self {
            settings,
            reached: Mutex::default(),
        }
    }

    /// Send `request` to its machine and hand `answered` what comes back, with each
    /// asset in it naming the repository as the window does. The first
    /// request for a machine waits for `ssh` to connect to it, and so does the first
    /// after its connection ended. A connection this makes hands `tell` each change
    /// its server reports in a repository the window has open there, named as the
    /// window names it. One that replaces a connection that ended hands it first a
    /// notice for each repository it opened again.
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
        match self.connection(&request.machine, tell, |open| keep(open, &request)) {
            Ok(connection) => {
                let names = request.asset_names();
                connection.send(
                    &request.command,
                    request.arguments,
                    Box::new(move |answer| {
                        answered(answer.map(|value| names.in_the_windows_words(value)));
                    }),
                );
            }
            Err(refusal) => answered(Err(refusal)),
        }
    }

    /// The bytes `fetch` asks its machine for, once they have all arrived, with the
    /// type to serve them as. It asks only for a file in a repository the window has
    /// open there, as a file here is read only from an open repository: an image a
    /// Markdown file names is an address its author chose, and no such address may
    /// start a connection to a machine the user never opened. For that repository
    /// it makes a connection as `send` does, and tells `tell` the same.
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
    pub fn fetch(
        &self,
        fetch: &Fetch,
        tell: impl Fn(Notice) + Send + Sync + 'static,
    ) -> Result<(Vec<u8>, &'static str), Value> {
        if !self.has_open(fetch) {
            let (machine, path) = (&fetch.machine, &fetch.repo);
            let name = Name { machine, path };
            return Err(rejection(
                "not_open",
                &format!("Repository not open: {name}"),
            ));
        }

        let connection = self.connection(&fetch.machine, tell, |_| {})?;
        let (fetched, arrived) = mpsc::channel();
        connection.read(
            &fetch.url,
            Box::new(move |bytes| {
                let _ = fetched.send(bytes);
            }),
        );
        let bytes = arrived
            .recv()
            .expect("a connection answers or rejects every request")?;

        Ok((bytes, fetch.mime))
    }

    /// Whether the window has the repository `fetch` reads from open on its machine.
    fn has_open(&self, fetch: &Fetch) -> bool {
        self.reached
            .lock()
            .unwrap()
            .get(&fetch.machine)
            .is_some_and(|known| known.open.lock().unwrap().contains_key(&fetch.repo))
    }

    /// The connection to `machine`, made first when it has none or its last one
    /// ended. `keep` is handed the repositories open there before any other request
    /// can find the connection.
    fn connection(
        &self,
        machine: &str,
        tell: impl Fn(Notice) + Send + Sync + 'static,
        keep: impl FnOnce(&Open),
    ) -> Result<Arc<Connection>, Value> {
        let Some(settings) = &self.settings else {
            return Err(rejection(
                "machines_unavailable",
                "This Trunk does not open repositories on other machines yet.",
            ));
        };
        let mut reached = self.reached.lock().unwrap();
        if reached
            .get(machine)
            .is_none_or(|known| known.connection.has_ended())
        {
            let open = reached
                .get(machine)
                .map(|known| Arc::clone(&known.open))
                .unwrap_or_default();
            let named = machine.to_owned();
            let watched = Arc::clone(&open);
            let tell = Arc::new(tell);
            let relay = Arc::clone(&tell);
            let connection = Connection::start(settings, machine, move |change| {
                if let Some(change) = as_the_window_names_it(&named, &watched, change) {
                    relay(Notice::of(change));
                }
            })
            .map_err(|error| {
                rejection(
                    "machine_unreachable",
                    &format!("Could not connect to {machine}: {error}"),
                )
            })?;
            let opened = open.lock().unwrap().clone();
            for (path, hidden) in opened {
                reopen(&connection, &path, hidden);
                tell(Notice::server_replaced(machine, &path));
            }
            reached.insert(
                machine.to_owned(),
                Reached {
                    connection: Arc::new(connection),
                    open,
                },
            );
        }

        let known = &reached[machine];
        keep(&known.open);
        let connection = Arc::clone(&known.connection);
        drop(reached);

        Ok(connection)
    }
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
/// What the machines tell the window about a repository it has open there is emitted
/// as this Trunk's own `repo-changed`, so the tab hears it as it hears a change here.
pub fn forward<R: Runtime>(app: AppHandle<R>, request: Request, resolver: InvokeResolver<R>) {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Machines>()
            .send(request, telling(&app), move |answer| match answer {
                Ok(value) => resolver.resolve(value),
                Err(error) => resolver.reject(error),
            });
    });
}

/// The bytes the asset URL `url` names on another machine, and their type.
///
/// The server there reads them. `None` when the URL names a repository on this
/// machine. It waits for the bytes, so it is called off the thread that delivered
/// the request.
///
/// # Errors
///
/// Returns what `Machines::fetch` does.
pub fn fetch<R: Runtime>(
    app: &AppHandle<R>,
    url: &str,
) -> Option<Result<(Vec<u8>, &'static str), Value>> {
    let fetch = Fetch::of(url)?;

    Some(app.state::<Machines>().fetch(&fetch, telling(app)))
}

/// What tells the window of `app` each thing the machines have to say about a
/// repository it has open there.
fn telling<R: Runtime>(app: &AppHandle<R>) -> impl Fn(Notice) + Send + Sync + 'static {
    let window = app.clone();

    move |notice| {
        let _ = window.emit("repo-changed", notice);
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
        let fetch = Fetch::of(
            "trunk-asset://asset/?repo=ssh%3A%2F%2Fdelta%2FUsers%2Fada%2Fmy%20repo&rev=index&path=img%2Fa%20b.png&v=7",
        );

        assert_eq!(
            fetch,
            Some(Fetch {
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
        let fetch =
            Fetch::of("trunk-asset://asset/?repo=ssh%3A%2F%2Fdelta%2Fr&rev=head&path=page.html");

        assert_eq!(
            fetch.map(|fetch| fetch.mime),
            Some("application/octet-stream")
        );
    }

    #[test]
    fn an_asset_on_this_machine_is_no_fetch() {
        assert_eq!(
            Fetch::of("trunk-asset://asset/?repo=%2Fr&rev=head&path=a.png"),
            None
        );
    }

    #[test]
    fn an_answer_names_each_asset_of_its_repository_as_the_window_names_it() {
        let request = request(json!({ "path": "ssh://delta/Users/ada/my repo" })).unwrap();
        let answer = json!({ "rows": [{
            "html": "<img src=\"trunk-asset://asset/?repo=%2FUsers%2Fada%2Fmy%20repo&amp;rev=head&amp;path=a.png\">",
            "lines": 3,
        }] });

        let read = request.asset_names().in_the_windows_words(answer);

        assert_eq!(
            read,
            json!({ "rows": [{
                "html": "<img src=\"trunk-asset://asset/?repo=ssh%3A%2F%2Fdelta%2FUsers%2Fada%2Fmy%20repo&amp;rev=head&amp;path=a.png\">",
                "lines": 3,
            }] })
        );
    }

    #[test]
    fn an_answer_keeps_every_other_mention_of_its_repository() {
        let request = request(json!({ "path": "ssh://delta/r" })).unwrap();
        let answer = json!([
            "trunk-asset://asset/?repo=%2Frepo&rev=head&path=a.png",
            "the repository at /r, or %2Fr&",
        ]);

        let read = request.asset_names().in_the_windows_words(answer.clone());

        assert_eq!(read, answer);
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
        let machines = Machines::new(Settings::from_environment(only_the_server));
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
