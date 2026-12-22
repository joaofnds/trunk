//! What the viewing side sends a machine across the life and death of its connections.
//! Each connection here is a script that plays a server, run in place of reaching the
//! machine. One writes down each line it reads
//! and answers every command with nothing, except the one that makes it hang up and
//! the one for a commit message, and every request for an asset with three bytes. The
//! other keeps its answer until it has heard a beat, and a third answers with bytes
//! nothing asked for. The grace of a try at connecting runs out, and the time it
//! may take passes, when a test says so, and never by the clock.
#![cfg(unix)]

#[path = "common/deadlines.rs"]
mod deadlines;

use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::ipc::InvokeBody;
use tempfile::TempDir;
use trunk_git::error::TrunkError;
use trunk_lib::machines::{
    Answer, AssetRequest, Machines, Notice, Refused, Request, Settings, Unreached,
};

use deadlines::Deadlines;

/// The version the scripts' first message names, this Trunk's own, since a viewer
/// follows no server on another.
const TRUNK: &str = env!("CARGO_PKG_VERSION");

const MAX_REQUEST_BYTES: usize = 1024;

/// The command the script answers by ending the connection.
const HANGS_UP: &str = "hang_up";

/// The command the script answers with `A_MESSAGE_NAMING_AN_ASSET`.
const READS_A_MESSAGE: &str = "get_head_commit_message";

/// A commit message that holds the URL of an asset in `/repository`, written as that
/// repository's server writes one.
const A_MESSAGE_NAMING_AN_ASSET: &str =
    "see trunk-asset://asset/?repo=%2Frepository&rev=head&path=logo.png";

/// Far longer than any answer takes, so that a command nothing answers fails its test
/// in place of hanging it.
const DEADLINE: Duration = Duration::from_mins(1);

/// Held while a connection may be made, so that the tests of this file start one
/// script at a time. A script started while another test's thread is making the
/// pipes of its own was seen to inherit them, on macOS, and it then holds that
/// test's output open after the script that wrote to it has ended, so the
/// connection never ends.
static ONE_CONNECTION_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A machine named `delta` whose every connection is the script, and what the
/// script was sent.
struct Delta {
    machines: Arc<Machines>,
    heard: PathBuf,
    /// The reading end of a pipe that a script which opens it holds for as long as
    /// it runs.
    running: Hold,
    told: Arc<Told>,
    signs: Signs,
    deadlines: Deadlines,
    _directory: TempDir,
}

/// Files a test makes to change what the script does from then on.
struct Signs {
    /// While this file is there the script ends every connection before it says
    /// anything, as one to a machine that does not answer ends.
    away: PathBuf,
    /// While this file is there a connection ends as soon as it is made.
    brief: PathBuf,
    /// While this file is there a connection to the machine it names is taken and
    /// never answered, as one is when what a machine is sent is dropped on the way.
    silent: PathBuf,
    /// Where a silent script waits for as long as it runs, whatever becomes of its
    /// own input, by writing until the pipe is full.
    held: Hold,
    /// While this file names a repository, a script keeps back its answer to the
    /// command that opens it.
    kept_back: PathBuf,
    /// While this file is there a script keeps back its first message.
    late: PathBuf,
    /// Where a script waits before it says what it keeps back, by writing more than
    /// the pipe takes, so it says it once a test has read it all.
    keeping: Hold,
}

/// A pipe a script holds open, or waits at by writing more to it than it takes. Its
/// reading end is held for as long as the test runs, so a script never waits to open
/// it, where it could wait for ever, and every script waiting to write is ended when
/// the test is, however that comes about. Of two scripts waiting to read a pipe, one
/// may never see the writing end go.
struct Hold {
    pipe: PathBuf,
    reading: File,
}

impl Hold {
    fn at(path: PathBuf) -> Self {
        let pipe = pipe_at(path);
        let reading = File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&pipe)
            .unwrap();

        Self { pipe, reading }
    }

    /// A reading end of the pipe, once a script has it open to write. Opening a
    /// pipe to read waits for that.
    fn read_once_a_script_writes(&self) -> File {
        let pipe = self.pipe.clone();
        let (opened, open) = mpsc::channel();
        std::thread::spawn(move || opened.send(File::open(pipe)));

        open.recv_timeout(DEADLINE)
            .expect("a script writes to the pipe")
            .unwrap()
    }

    /// What a script keeps back at the pipe, once it has come that far.
    fn kept_back(&self) -> KeptBack {
        KeptBack {
            pipe: self.pipe.clone(),
            reading: self.read_once_a_script_writes(),
        }
    }
}

/// What the window was told, and what wakes a test that waits to be told more.
#[derive(Default)]
struct Told {
    notices: Mutex<Vec<Value>>,
    more: Condvar,
}

/// Why a connection that ended before its server said anything failed, as the user
/// is told it.
const NEVER_ANSWERED: &str = "the connection ended before its server answered";

impl Delta {
    fn reachable() -> Self {
        Self::served_by(server_script)
    }

    fn answering_only_after_a_beat() -> Self {
        Self::served_by(|_, _, _| BEAT_FIRST_SCRIPT.into())
    }

    fn answering_what_nothing_asked() -> Self {
        Self::served_by(|_, running, _| unasked_script(running))
    }

    /// `script` is given the file it writes what it hears to, the pipe it may hold
    /// open while it runs, and the signs it looks for.
    fn served_by(script: impl Fn(&Path, &Path, &Signs) -> String) -> Self {
        let directory = TempDir::new().unwrap();
        let heard = directory.path().join("heard");
        let signs = Signs {
            away: directory.path().join("away"),
            brief: directory.path().join("brief"),
            silent: directory.path().join("silent"),
            held: Hold::at(directory.path().join("held")),
            kept_back: directory.path().join("kept-back"),
            late: directory.path().join("late"),
            keeping: Hold::at(directory.path().join("keeping")),
        };
        let running = Hold::at(directory.path().join("running"));
        let settings = Some(Settings::program(program_at(
            directory.path().join("server"),
            &script(&heard, &running.pipe, &signs),
        )));

        let deadlines = Deadlines::default();

        Self {
            machines: Arc::new(Machines::new(settings, deadlines.deadline())),
            heard,
            running,
            told: Arc::default(),
            signs,
            deadlines,
            _directory: directory,
        }
    }

    /// What `command` answers for the repository at `path` on the machine.
    fn answer(&self, command: &str, path: &str) -> Answer {
        self.answer_to(command, json!({ "path": format!("tailnet://delta{path}") }))
    }

    /// What hiding the ref `hidden` answers for the repository at `path` there.
    fn hide(&self, path: &str, hidden: &str) -> Answer {
        let arguments = json!({
            "path": format!("tailnet://delta{path}"),
            "visibility": { "hiddenRefs": [hidden], "hiddenStashes": [] },
            "loaded": 200,
        });

        self.answer_to("set_ref_visibility", arguments)
    }

    fn answer_to(&self, command: &str, arguments: Value) -> Answer {
        let connecting = one_connection_at_a_time();
        let answer = self
            .sent(command, arguments)
            .recv_timeout(DEADLINE)
            .expect("the command is answered");
        drop(connecting);

        answer
    }

    /// Where the answer to `command` arrives. It is sent from a thread of its own,
    /// since the first request for a machine waits for its connection where it is
    /// sent.
    fn sent(&self, command: &str, arguments: Value) -> mpsc::Receiver<Answer> {
        let request = Request::of(command, &InvokeBody::Json(arguments)).unwrap();
        let (machines, tell) = (Arc::clone(&self.machines), self.telling());
        let (answered, answers) = mpsc::channel();

        std::thread::spawn(move || {
            machines.send(request, tell, move |answer| {
                let _ = answered.send(answer);
            });
        });

        answers
    }

    /// What the machine answers when asked `command` about itself.
    fn ask(&self, command: &str) -> Result<Answer, Refused> {
        let connecting = one_connection_at_a_time();
        let (answered, answers) = mpsc::channel();
        let asked = self.machines.ask(
            "delta",
            command,
            serde_json::Map::new(),
            self.telling(),
            move |answer| {
                let _ = answered.send(answer);
            },
        );
        let answer = asked.map(|()| {
            answers
                .recv_timeout(DEADLINE)
                .expect("the question is answered")
        });
        drop(connecting);

        answer
    }

    /// Sends `command` for the repository at `path` on the machine, which is silent,
    /// and returns once the script that serves its connection has stopped saying
    /// anything, with where the answer arrives.
    fn asks_and_is_left_waiting(&self, command: &str, path: &str) -> mpsc::Receiver<Answer> {
        let connecting = one_connection_at_a_time();
        let answers = self.sent(command, json!({ "path": format!("tailnet://delta{path}") }));
        self.wait_for_its_server_to_be_silent();
        drop(connecting);

        answers
    }

    /// What the window is served when it asks for `file` at HEAD in the repository at
    /// `path` on the machine: the bytes and their type.
    fn asset(&self, path: &str, file: &str) -> Result<(Vec<u8>, &'static str), Value> {
        let asset = AssetRequest::of(&format!(
            "trunk-asset://asset/?repo=tailnet%3A%2F%2Fdelta{path}&rev=head&path={file}"
        ))
        .unwrap();

        let machines = Arc::clone(&self.machines);
        let tell = self.telling();
        let (answered, answers) = mpsc::channel();

        let connecting = one_connection_at_a_time();
        std::thread::spawn(move || answered.send(machines.asset(&asset, tell)));
        let served = answers
            .recv_timeout(DEADLINE)
            .expect("the asset is answered");
        drop(connecting);

        served
    }

    /// What keeps each thing the machines tell the window, for `told` to read.
    fn telling(&self) -> impl Fn(Notice) + Send + Sync + 'static {
        let told = Arc::clone(&self.told);

        move |notice| {
            let notice = serde_json::to_value(notice).unwrap();
            told.notices.lock().unwrap().push(notice);
            told.more.notify_all();
        }
    }

    /// The machine refuses every connection from now on.
    fn stops_answering(&self) {
        std::fs::write(&self.signs.away, "").unwrap();
    }

    /// Each connection made from now on ends as soon as it is made.
    fn ends_each_connection_once_made(&self) {
        std::fs::write(&self.signs.brief, "").unwrap();
    }

    /// The machine accepts connections again, and answers on them.
    fn answers_again(&self) {
        std::fs::remove_file(&self.signs.away).unwrap();
        if self.signs.silent.exists() {
            std::fs::remove_file(&self.signs.silent).unwrap();
        }
    }

    /// Every connection to the machine is taken and never answered from now on.
    fn goes_silent(&self) {
        std::fs::write(&self.signs.silent, "delta").unwrap();
    }

    /// The window asks for one more try at connecting to the machine, and the try
    /// is over.
    fn reconnect(&self) {
        let connecting = one_connection_at_a_time();
        self.tried_again()
            .recv_timeout(DEADLINE)
            .expect("the try is over");
        drop(connecting);
    }

    /// The window asks for one more try at connecting to the machine, which is
    /// silent. Returns once the script of that try has stopped saying anything, with
    /// what hears of the try being over.
    fn reconnects_and_is_left_waiting(&self) -> mpsc::Receiver<()> {
        let connecting = one_connection_at_a_time();
        let over = self.tried_again();
        self.wait_for_its_server_to_be_silent();
        drop(connecting);

        over
    }

    /// The window asks for one more try at connecting to the machine, and the try
    /// stops in a panic as soon as it has something to tell the window.
    fn reconnect_stops_unexpectedly(&self) {
        let machines = Arc::clone(&self.machines);
        let (tried, over) = mpsc::channel();

        let connecting = one_connection_at_a_time();
        std::thread::spawn(move || {
            machines.reconnect("delta", |_| panic!("the window cannot be told"));
            let _ = tried.send(());
        });
        let stopped = over.recv_timeout(DEADLINE);
        drop(connecting);

        assert_eq!(stopped, Err(mpsc::RecvTimeoutError::Disconnected));
    }

    /// What hears of one more try at connecting being over. The try is made on a
    /// thread of its own, since it waits for the connection.
    fn tried_again(&self) -> mpsc::Receiver<()> {
        let (machines, tell) = (Arc::clone(&self.machines), self.telling());
        let (tried, over) = mpsc::channel();

        std::thread::spawn(move || {
            machines.reconnect("delta", tell);
            let _ = tried.send(());
        });

        over
    }

    /// Returns once a silent script writes to the pipe that holds it, which it
    /// does when it has nothing more to say.
    fn wait_for_its_server_to_be_silent(&self) {
        self.signs.held.read_once_a_script_writes();
    }

    /// A script keeps back its answer to the opening of the repository at `path`
    /// from now on.
    fn keeps_back_the_opening_of(&self, path: &str) {
        std::fs::write(&self.signs.kept_back, path).unwrap();
    }

    /// A script keeps back its first message from now on.
    fn keeps_back_its_first_message(&self) {
        std::fs::write(&self.signs.late, "").unwrap();
    }

    /// Returns once a script keeps back its first message, with what the kept
    /// message is let go through.
    fn wait_for_its_first_message_to_be_kept_back(&self) -> KeptBack {
        self.signs.keeping.kept_back()
    }

    /// Sends `command` for the repository at `path` on the machine, whose script
    /// keeps back its first message. Returns once the script has run that far, with
    /// where the answer arrives and what the kept message is let go through.
    fn asks_and_the_first_message_is_kept_back(
        &self,
        command: &str,
        path: &str,
    ) -> (mpsc::Receiver<Answer>, KeptBack) {
        self.keeps_back_its_first_message();

        let connecting = one_connection_at_a_time();
        let answers = self.sent(command, json!({ "path": format!("tailnet://delta{path}") }));
        let kept = self.signs.keeping.kept_back();
        drop(connecting);

        (answers, kept)
    }

    /// The window asks for one more try at connecting to the machine, whose script
    /// keeps back the answer to an opening. Returns once the script was asked for
    /// that opening, with what the kept answer is let go through.
    fn reconnects_up_to_the_opening_kept_back(&self) -> KeptBack {
        let connecting = one_connection_at_a_time();
        let _over = self.tried_again();
        let kept = self.signs.keeping.kept_back();
        drop(connecting);

        kept
    }

    /// Every try at connecting made so far has gone on for longer than goes unsaid.
    fn grace_for_a_try_passes(&self) {
        self.deadlines.grace_passes();
    }

    /// The first try at connecting made has gone on for longer than goes unsaid,
    /// and no try made after it has.
    fn grace_for_its_first_try_passes(&self) {
        self.deadlines.grace_passes_for_the_first(1);
    }

    /// Every link made so far has carried nothing for as long as a link may.
    fn silence_passes(&self) {
        self.deadlines.silence_passes();
    }

    /// Every try at connecting made so far has had the time a try may take, which
    /// is longer than goes unsaid.
    fn time_for_a_try_passes(&self) {
        self.deadlines.pass();
    }

    /// Returns once every script that held the pipe open has ended, which is when
    /// reading the pipe finds its end.
    fn wait_for_its_server_to_end(&self) {
        let running = self.running.reading.try_clone().unwrap();
        assert_eq!(
            unsafe { libc::fcntl(running.as_raw_fd(), libc::F_SETFL, 0) },
            0
        );

        let read = read_to_its_end(&self.running.pipe, running);

        assert_eq!(read, 0);
    }

    /// What the window was told about the machine's repositories, as it reads it.
    fn told(&self) -> Vec<Value> {
        self.told.notices.lock().unwrap().clone()
    }

    /// What the window was told once it has been told `count` things, which the
    /// machines tell it from threads of their own.
    fn told_once(&self, count: usize) -> Vec<Value> {
        let (notices, waited) = self
            .told
            .more
            .wait_timeout_while(self.told.notices.lock().unwrap(), DEADLINE, |told| {
                told.len() < count
            })
            .unwrap();
        let told = notices.clone();
        drop(notices);
        assert!(!waited.timed_out(), "the window was told only {told:?}");

        told
    }

    /// Each connection made and each request sent, oldest first. None when the
    /// script never ran.
    fn heard(&self) -> Vec<String> {
        std::fs::read_to_string(&self.heard)
            .unwrap_or_default()
            .lines()
            .map(|line| {
                serde_json::from_str::<Value>(line).map_or_else(|_| line.into(), |sent| said(&sent))
            })
            .collect()
    }
}

/// What a script keeps back, its first message or its answer to an opening, for as
/// long as this is held.
struct KeptBack {
    pipe: PathBuf,
    reading: File,
}

impl KeptBack {
    /// The script says what it kept back, having written all it had to write here.
    fn let_go(self) {
        read_to_its_end(&self.pipe, self.reading);
    }
}

/// How many bytes `reading` took from `pipe` until nothing held it open to write.
///
/// # Panics
///
/// Panics with every process that has `pipe` open when its end does not come.
fn read_to_its_end(pipe: &Path, mut reading: File) -> usize {
    let (ended, end) = mpsc::channel();
    std::thread::spawn(move || ended.send(reading.read_to_end(&mut Vec::new())));

    end.recv_timeout(DEADLINE)
        .unwrap_or_else(|_| panic!("the pipe is still open in:\n{}", holders_of(pipe)))
        .unwrap()
}

/// Every process that has `pipe` open, as `lsof` lists them. All open files are
/// listed and searched because `lsof` finds none when it is asked for a pipe by path.
fn holders_of(pipe: &Path) -> String {
    let pipe = pipe.canonicalize().unwrap();
    let listed = Command::new("lsof").arg("-nPw").output().unwrap();

    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter(|open| open.contains(pipe.to_str().unwrap()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A new program at `path` that runs `script`.
fn program_at(path: PathBuf, script: &str) -> PathBuf {
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();

    path
}

/// A new pipe at `path`.
fn pipe_at(path: PathBuf) -> PathBuf {
    let named = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(named.as_ptr(), 0o600) }, 0);

    path
}

fn one_connection_at_a_time() -> MutexGuard<'static, ()> {
    ONE_CONNECTION_AT_A_TIME
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// A request as these tests name it. A command is what it is, the repository it acts
/// on, and the refs it hides when it hides any. A request for an asset is its URL.
fn said(sent: &Value) -> String {
    if let Some(url) = sent["asset"].as_str() {
        return format!("asset {url}");
    }

    let command = sent["cmd"].as_str().unwrap();
    let Some(path) = sent["args"]["path"].as_str() else {
        return command.into();
    };
    let command = format!("{command} {path}");
    let Some(hidden) = sent["args"]["visibility"]["hiddenRefs"].as_array() else {
        return command;
    };

    let hidden: Vec<&str> = hidden.iter().filter_map(Value::as_str).collect();
    format!("{command} hiding {}", hidden.join(" "))
}

/// The first message names a beat so rare that none falls due inside a test. It
/// holds the pipe at `running` open for as long as it runs.
fn server_script(heard: &Path, running: &Path, signs: &Signs) -> String {
    format!(
        r#"#!/bin/sh
heard='{heard}'
exec 3<>'{running}'
if [ "$(cat '{silent}' 2>/dev/null)" = "$1" ]; then
	echo silent >>"$heard"
	while printf '%1024s' ' '; do :; done 2>/dev/null >'{held}'
	exit 255
fi
if [ -e '{away}' ]; then
	echo refused >>"$heard"
	exit 255
fi
echo connected >>"$heard"
[ -e '{late}' ] && printf '%70000s' ' ' >'{keeping}'
printf '{{"trunk":"{TRUNK}","beatMs":3600000,"maxRequestBytes":{MAX_REQUEST_BYTES}}}\n'
[ -e '{brief}' ] && exit 0
while read -r line; do
	printf '%s\n' "$line" >>"$heard"
	case "$line" in
	*'"{HANGS_UP}"'*) exit 0 ;;
	esac
	if [ -s '{kept_back}' ]; then
		case "$line" in
		*"\"path\":\"$(cat '{kept_back}')\""*'"open_repo"'*) printf '%70000s' ' ' >'{keeping}' ;;
		esac
	fi
	id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
	case "$line" in
	*'"asset"'*) printf '{{"id":%s,"bytes":3,"mime":"text/html"}}\nPNG' "$id" ;;
	*'"{READS_A_MESSAGE}"'*) printf '{{"id":%s,"ok":"%s"}}\n' "$id" '{A_MESSAGE_NAMING_AN_ASSET}' ;;
	*) printf '{{"id":%s,"ok":null}}\n' "$id" ;;
	esac
done
"#,
        heard = heard.display(),
        away = signs.away.display(),
        brief = signs.brief.display(),
        silent = signs.silent.display(),
        held = signs.held.pipe.display(),
        kept_back = signs.kept_back.display(),
        late = signs.late.display(),
        keeping = signs.keeping.pipe.display(),
        running = running.display()
    )
}

/// A server that keeps the answer to a command until it has heard a beat. Its first
/// message names a beat every millisecond.
const BEAT_FIRST_SCRIPT: &str = concat!(
    r#"#!/bin/sh
printf '{"trunk":""#,
    env!("CARGO_PKG_VERSION"),
    r#"","beatMs":1,"maxRequestBytes":1024}\n'
owed=
while read -r line; do
	case "$line" in
	*'"beat"'*)
		if [ -n "$owed" ]; then
			printf '{"id":%s,"ok":null}\n' "$owed"
			owed=
		fi
		;;
	*) owed=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p') ;;
	esac
done
"#
);

/// A server that answers its first request with a raw reply to a request nothing
/// made, stating more bytes than any machine holds, and then goes on reading. It
/// holds the pipe at `running` open for as long as it runs.
fn unasked_script(running: &Path) -> String {
    format!(
        r#"#!/bin/sh
exec 3<>'{running}'
printf '{{"trunk":"{TRUNK}","beatMs":3600000,"maxRequestBytes":{MAX_REQUEST_BYTES}}}\n'
read -r line
printf '{{"id":999,"bytes":18446744073709551615,"mime":"image/png"}}\n'
while read -r line; do :; done
"#,
        running = running.display()
    )
}

fn connection_ended() -> Answer {
    Err(Value::String(
        TrunkError::new(
            "connection_ended",
            "The connection to delta ended before it answered.",
        )
        .to_json(),
    ))
}

fn machine_not_connected() -> Answer {
    Err(Value::String(
        TrunkError::new("machine_not_connected", "Not connected to delta.").to_json(),
    ))
}

fn machine_unreachable(why: &str) -> Answer {
    Err(Value::String(
        TrunkError::new(
            "machine_unreachable",
            format!("Could not connect to delta: {why}"),
        )
        .to_json(),
    ))
}

fn not_open(name: &str) -> Value {
    Value::String(TrunkError::new("not_open", format!("Repository not open: {name}")).to_json())
}

#[test]
fn an_asset_of_a_repository_open_on_a_machine_is_read_there_and_typed_here() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();

    let served = delta.asset("/repository", "logo.png");

    assert_eq!(served, Ok((b"PNG".to_vec(), "image/png")));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "asset trunk-asset://asset/?repo=%2Frepository&rev=head&path=logo.png"
        ]
    );
}

#[test]
fn an_asset_of_a_repository_the_window_has_not_opened_reaches_no_machine() {
    let delta = Delta::reachable();

    let served = delta.asset("/repository", "logo.png");

    assert_eq!(served, Err(not_open("tailnet://delta/repository")));
    assert_eq!(delta.heard(), [] as [&str; 0]);
}

#[test]
fn an_oversized_open_does_not_make_the_repository_available_to_assets() {
    let delta = Delta::reachable();
    let path = format!("/{}", "x".repeat(MAX_REQUEST_BYTES));
    delta.answer("open_repo", &path).unwrap_err();

    let served = delta.asset(&path, "logo.png");

    assert_eq!(served, Err(not_open(&format!("tailnet://delta{path}"))));
    assert_eq!(delta.heard(), ["connected"]);
}

#[test]
fn an_asset_of_a_repository_the_window_closed_is_not_asked_for() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer("close_repo", "/repository").unwrap();

    let served = delta.asset("/repository", "logo.png");

    assert_eq!(served, Err(not_open("tailnet://delta/repository")));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "close_repo /repository"
        ]
    );
}

#[test]
fn an_asset_asked_for_after_its_connection_ended_is_read_on_a_new_one() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    let served = delta.asset("/repository", "logo.png");

    assert_eq!(served, Ok((b"PNG".to_vec(), "image/png")));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "hang_up /repository",
            "connected",
            "open_repo /repository",
            "asset trunk-asset://asset/?repo=%2Frepository&rev=head&path=logo.png"
        ]
    );
    assert_eq!(delta.told(), replaced("/repository"));
}

#[test]
fn an_answer_reaches_the_window_as_the_server_wrote_it() {
    let delta = Delta::reachable();

    let message = delta.answer(READS_A_MESSAGE, "/repository");

    assert_eq!(message, Ok(json!(A_MESSAGE_NAMING_AN_ASSET)));
}

#[test]
fn a_write_over_the_servers_byte_limit_is_refused_without_sending_it() {
    let delta = Delta::reachable();
    let arguments = json!({
        "path": "tailnet://delta/repository",
        "subject": "update",
        "body": "é".repeat(MAX_REQUEST_BYTES / 2),
    });

    let refusal = delta.answer_to("create_commit", arguments).unwrap_err();
    let next = delta.answer("get_status", "/repository");

    let error: Value = serde_json::from_str(refusal.as_str().unwrap()).unwrap();
    assert_eq!(error["code"], "machine_refused");
    assert_eq!(next, Ok(Value::Null));
    assert_eq!(delta.heard(), ["connected", "get_status /repository"]);
}

#[test]
fn a_server_that_answers_what_nothing_asked_is_ended() {
    let delta = Delta::answering_what_nothing_asked();

    let waiting = delta.answer("get_status", "/repository");

    assert_eq!(waiting, connection_ended());
    delta.wait_for_its_server_to_end();
}

#[test]
fn a_command_waiting_when_its_connection_ends_is_rejected_and_sent_once() {
    let delta = Delta::reachable();

    let waiting = delta.answer(HANGS_UP, "/repository");
    let next = delta.answer("get_status", "/repository");

    assert_eq!(waiting, connection_ended());
    assert_eq!(next, Ok(Value::Null));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "hang_up /repository",
            "connected",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_opens_the_repository_the_window_has_open_before_it_answers() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "hang_up /repository",
            "connected",
            "open_repo /repository",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_tells_the_window_the_server_of_each_repository_it_opened_was_replaced() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(delta.told(), replaced("/repository"));
}

#[test]
fn a_new_connection_hides_the_refs_the_window_hid_before_it_answers() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(4),
        [
            "connected",
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/topic",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_hides_only_what_the_window_hid_last() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.hide("/repository", "refs/heads/other").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(6),
        [
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/other",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_keeps_the_last_refs_sent_before_an_oversized_change() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta
        .hide("/repository", &"x".repeat(MAX_REQUEST_BYTES))
        .unwrap_err();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(4),
        [
            "connected",
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/topic",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_repository_the_window_opens_again_keeps_the_refs_it_hid() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(6),
        [
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/topic",
            "get_status /repository"
        ]
    );
}

/// What a second connection is sent after the window opened a repository and closed
/// it with `closes` on the first.
fn heard_after_closing_with(closes: &str) -> Vec<String> {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(closes, "/repository").unwrap();
    delta.answer(HANGS_UP, "/other").unwrap_err();

    delta.answer("get_status", "/other").unwrap();

    delta.heard().split_off(5)
}

#[test]
fn a_new_connection_leaves_a_repository_the_window_closed_unopened() {
    assert_eq!(
        heard_after_closing_with("close_repo"),
        ["get_status /other"]
    );
}

#[test]
fn a_new_connection_leaves_a_repository_the_window_force_closed_unopened() {
    assert_eq!(
        heard_after_closing_with("force_close_repo"),
        ["get_status /other"]
    );
}

#[test]
fn a_new_connection_leaves_a_repository_closed_before_its_refs_were_hidden_unopened() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer("close_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.answer(HANGS_UP, "/other").unwrap_err();

    delta.answer("get_status", "/other").unwrap();

    assert_eq!(delta.heard().split_off(6), ["get_status /other"]);
}

#[test]
fn a_connection_is_sent_beats_at_the_pace_its_servers_first_message_names() {
    let delta = Delta::answering_only_after_a_beat();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, Ok(Value::Null));
}

fn connected() -> Value {
    json!({ "machine": "delta", "connected": true, "reason": null, "needs_a_change": false })
}

/// What the window is told while delta is not connected, with `why` the last try at
/// it failed, when one was made.
fn not_connected(why: Option<&str>) -> Value {
    json!({ "machine": "delta", "connected": false, "reason": why, "needs_a_change": false })
}

/// What the window is told when the repository at `path` has a new server: that its
/// server was replaced, and that the review store there may have been written.
fn replaced(path: &str) -> [Value; 2] {
    [
        json!({ "repo": format!("tailnet://delta{path}"), "paths": [], "server_replaced": true }),
        Value::Null,
    ]
}

#[test]
fn a_connection_that_ends_while_its_machine_answers_is_made_again_with_no_request() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();

    delta.answer(HANGS_UP, "/repository").unwrap_err();

    assert_eq!(delta.told_once(2), replaced("/repository"));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "hang_up /repository",
            "connected",
            "open_repo /repository"
        ]
    );
}

#[test]
fn a_connection_that_carries_nothing_for_too_long_is_ended_and_made_again() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();

    delta.silence_passes();

    assert_eq!(delta.told_once(2), replaced("/repository"));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "connected",
            "open_repo /repository"
        ]
    );
}

#[test]
fn a_machine_whose_connection_carries_nothing_for_too_long_and_that_does_not_answer_is_told_as_not_connected()
 {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();

    delta.silence_passes();

    assert_eq!(delta.told_once(1), [not_connected(Some(NEVER_ANSWERED))]);
}

#[test]
fn a_machine_that_stops_answering_is_told_as_not_connected_with_why() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();

    delta.answer(HANGS_UP, "/repository").unwrap_err();

    assert_eq!(delta.told_once(1), [not_connected(Some(NEVER_ANSWERED))]);
}

#[test]
fn a_command_for_a_machine_that_is_not_connected_is_rejected_where_it_is_made() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, machine_not_connected());
    assert_eq!(delta.told_once(1), [not_connected(Some(NEVER_ANSWERED))]);
    assert_eq!(delta.heard().split_off(3), ["refused"]);
}

#[test]
fn a_first_command_for_a_machine_that_does_not_answer_is_rejected_with_why() {
    let delta = Delta::reachable();
    delta.stops_answering();

    let answer = delta.answer("open_repo", "/repository");

    assert_eq!(answer, machine_unreachable(NEVER_ANSWERED));
}

/// A machine whose connection ended while it was not answering, with `/repository`
/// open on it.
fn not_connected_with_a_repository_open() -> Delta {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    delta.told_once(1);

    delta
}

#[test]
fn a_machine_that_answers_again_is_connected_by_the_next_try() {
    let delta = not_connected_with_a_repository_open();
    delta.answers_again();

    delta.reconnect();

    let [replaced, reviews] = replaced("/repository");
    assert_eq!(delta.told().split_off(1), [replaced, reviews, connected()]);
    assert_eq!(
        delta.heard().split_off(3),
        ["refused", "connected", "open_repo /repository"]
    );
    assert_eq!(delta.answer("get_status", "/repository"), Ok(Value::Null));
}

#[test]
fn a_try_at_a_machine_that_is_connected_makes_no_connection() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();

    delta.reconnect();

    assert_eq!(delta.heard(), ["connected", "open_repo /repository"]);
    assert_eq!(delta.told(), [] as [Value; 0]);
}

#[test]
fn a_machine_that_still_does_not_answer_is_told_as_not_connected_after_each_try() {
    let delta = not_connected_with_a_repository_open();

    delta.reconnect();

    assert_eq!(
        delta.told(),
        [
            not_connected(Some(NEVER_ANSWERED)),
            not_connected(Some(NEVER_ANSWERED))
        ]
    );
}

#[test]
fn a_repository_closed_while_its_machine_is_not_connected_is_closed_at_once() {
    let delta = not_connected_with_a_repository_open();
    delta.answer("open_repo", "/other").unwrap_err();

    let closed = delta.answer("close_repo", "/repository");

    assert_eq!(closed, Ok(Value::Null));
    assert_eq!(delta.told().split_off(1), [connected()]);
    assert_eq!(delta.heard().split_off(3), ["refused"]);
}

#[test]
fn a_machine_left_with_nothing_open_while_not_connected_is_connected_by_its_next_request() {
    let delta = not_connected_with_a_repository_open();
    delta.answer("close_repo", "/repository").unwrap();
    delta.answers_again();

    let answer = delta.answer("get_status", "/other");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(
        delta.heard().split_off(3),
        ["refused", "connected", "get_status /other"]
    );
}

#[test]
fn a_connection_made_with_no_request_that_ends_before_one_is_not_made_again_at_once() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.ends_each_connection_once_made();

    delta.answer(HANGS_UP, "/repository").unwrap_err();

    assert_eq!(delta.told_once(3).split_off(2), [not_connected(None)]);
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "hang_up /repository",
            "connected"
        ]
    );
}

/// Why a try at connecting that was given up failed, as the user is told it.
fn did_not_answer_in_time() -> String {
    "it did not answer in time".into()
}

#[test]
fn a_first_command_for_a_machine_that_never_answers_is_rejected_once_its_try_has_had_its_time() {
    let delta = Delta::reachable();
    delta.goes_silent();
    let answer = delta.asks_and_is_left_waiting("open_repo", "/repository");

    delta.time_for_a_try_passes();

    assert_eq!(
        answer.recv_timeout(DEADLINE).unwrap(),
        machine_unreachable(&did_not_answer_in_time())
    );
}

#[test]
fn a_try_that_has_had_its_time_ends_its_server() {
    let delta = Delta::reachable();
    delta.goes_silent();
    let _answer = delta.asks_and_is_left_waiting("open_repo", "/repository");

    delta.time_for_a_try_passes();

    delta.wait_for_its_server_to_end();
}

#[test]
fn a_machine_that_goes_silent_is_told_as_not_connected_once_the_try_has_had_its_time() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.goes_silent();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    delta.wait_for_its_server_to_be_silent();

    delta.time_for_a_try_passes();

    assert_eq!(
        delta.told_once(2),
        [
            not_connected(None),
            not_connected(Some(&did_not_answer_in_time()))
        ]
    );
}

#[test]
fn a_try_that_waits_holds_up_no_command_for_another_machine() {
    let delta = Delta::reachable();
    delta.goes_silent();
    let _answer = delta.asks_and_is_left_waiting("open_repo", "/repository");

    let answer = delta.answer_to(
        "get_status",
        json!({ "path": "tailnet://gamma/repository" }),
    );

    assert_eq!(answer, Ok(Value::Null));
}

/// A machine that is not connected, with `/repository` open on it, and what hears
/// of the try at connecting that the window asked for and that is left waiting.
fn tried_while_silent() -> (Delta, mpsc::Receiver<()>) {
    let delta = not_connected_with_a_repository_open();
    delta.goes_silent();
    let over = delta.reconnects_and_is_left_waiting();

    (delta, over)
}

#[test]
fn a_command_for_a_machine_that_is_not_connected_is_rejected_at_once_while_a_try_at_it_waits() {
    let (delta, _over) = tried_while_silent();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, machine_not_connected());
}

#[test]
fn a_try_asked_for_while_one_waits_makes_no_second_connection() {
    let (delta, _over) = tried_while_silent();

    delta.reconnect();

    assert_eq!(delta.heard().split_off(3), ["refused", "silent"]);
}

#[test]
fn a_repository_closed_while_a_try_at_its_machine_waits_is_closed_at_once() {
    let (delta, _over) = tried_while_silent();

    let closed = delta.answer("close_repo", "/repository");

    assert_eq!(closed, Ok(Value::Null));
    assert_eq!(delta.told().split_off(1), [] as [Value; 0]);
}

#[test]
fn a_machine_left_with_nothing_open_while_it_is_tried_is_forgotten_when_the_try_is_given_up() {
    let (delta, over) = tried_while_silent();
    delta.answer("close_repo", "/repository").unwrap();

    delta.time_for_a_try_passes();
    over.recv_timeout(DEADLINE).unwrap();

    assert_eq!(delta.told().split_off(1), [connected()]);
}

#[test]
fn a_machine_forgotten_when_its_try_was_given_up_is_connected_by_its_next_request() {
    let (delta, over) = tried_while_silent();
    delta.answer("close_repo", "/repository").unwrap();
    delta.time_for_a_try_passes();
    over.recv_timeout(DEADLINE).unwrap();
    delta.answers_again();

    let answer = delta.answer("get_status", "/other");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(
        delta.heard().split_off(3),
        ["refused", "silent", "connected", "get_status /other"]
    );
}

#[test]
fn a_second_command_for_a_machine_at_its_first_try_is_sent_on_the_same_connection() {
    let delta = Delta::reachable();
    let (first, message) = delta.asks_and_the_first_message_is_kept_back("open_repo", "/a");

    let second = delta.sent("get_status", json!({ "path": "tailnet://delta/b" }));
    message.let_go();

    assert_eq!(first.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    assert_eq!(second.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    let mut heard = delta.heard();
    heard.sort();
    assert_eq!(heard, ["connected", "get_status /b", "open_repo /a"]);
}

/// A machine that was not connected with `/a` and `/b` open on it, in the middle
/// of the try that connects it again: its new server opened `/a` and keeps back
/// its answer to the opening of `/b`.
fn connected_again_up_to_its_second_repository() -> (Delta, KeptBack) {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/a").unwrap();
    delta.answer("open_repo", "/b").unwrap();
    delta.stops_answering();
    delta.answer(HANGS_UP, "/a").unwrap_err();
    delta.told_once(1);
    delta.answers_again();
    delta.keeps_back_the_opening_of("/b");
    let kept = delta.reconnects_up_to_the_opening_kept_back();

    (delta, kept)
}

#[test]
fn a_command_made_while_a_new_connection_opens_the_repositories_is_answered_on_it() {
    let (delta, opening) = connected_again_up_to_its_second_repository();

    let answer = delta.sent("get_status", json!({ "path": "tailnet://delta/a" }));
    opening.let_go();

    assert_eq!(answer.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    assert_eq!(
        delta.heard().split_off(5),
        ["connected", "open_repo /a", "open_repo /b", "get_status /a"]
    );
}

#[test]
fn a_repository_closed_while_a_new_connection_opens_the_repositories_is_closed_on_it() {
    let (delta, opening) = connected_again_up_to_its_second_repository();

    let closed = delta.sent("close_repo", json!({ "path": "tailnet://delta/b" }));
    opening.let_go();

    assert_eq!(closed.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    assert_eq!(
        delta.heard().split_off(5),
        ["connected", "open_repo /a", "open_repo /b", "close_repo /b"]
    );
}

#[test]
fn a_machine_whose_try_stopped_unexpectedly_is_connected_by_its_next_command() {
    let delta = not_connected_with_a_repository_open();
    delta.answers_again();
    delta.reconnect_stops_unexpectedly();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, Ok(Value::Null));
}

#[test]
fn a_repository_closed_on_a_machine_the_window_has_nothing_open_on_makes_no_connection() {
    let delta = Delta::reachable();

    let answer = delta.answer("force_close_repo", "/repository");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(delta.heard(), Vec::<String>::new());
}

#[test]
fn a_repository_closed_where_the_window_has_another_open_is_not_sent_to_the_machine() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/a").unwrap();

    let answer = delta.answer("close_repo", "/b");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(delta.heard(), ["connected", "open_repo /a"]);
}

/// A machine with `/repository` open on it that went silent, in the middle of the
/// try at connecting again that its connection ending began.
fn silent_while_connected_again() -> Delta {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.goes_silent();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    delta.wait_for_its_server_to_be_silent();

    delta
}

#[test]
fn a_try_at_connecting_again_that_outlasts_its_grace_is_told_as_not_connected_with_no_reason() {
    let delta = silent_while_connected_again();

    delta.grace_for_a_try_passes();

    assert_eq!(delta.told(), [not_connected(None)]);
}

#[test]
fn a_command_is_rejected_where_it_is_made_once_a_try_at_connecting_again_outlasted_its_grace() {
    let delta = silent_while_connected_again();
    delta.grace_for_a_try_passes();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, machine_not_connected());
}

#[test]
fn a_command_that_waits_for_a_try_at_connecting_again_is_rejected_when_its_grace_runs_out() {
    let delta = not_connected_with_a_repository_open();
    delta.answers_again();
    delta.reconnect_stops_unexpectedly();
    delta.goes_silent();
    let answer = delta.asks_and_is_left_waiting("get_status", "/repository");

    delta.grace_for_a_try_passes();

    assert_eq!(
        answer.recv_timeout(DEADLINE).unwrap(),
        machine_not_connected()
    );
}

/// A machine with `/repository` open on it, in the middle of the try at connecting
/// again that its connection ending began: its new server keeps back its first
/// message.
fn connected_again_up_to_its_first_message() -> (Delta, KeptBack) {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.keeps_back_its_first_message();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    let kept = delta.wait_for_its_first_message_to_be_kept_back();

    (delta, kept)
}

#[test]
fn a_machine_told_as_not_connected_at_the_grace_is_told_as_connected_once_its_server_answers() {
    let (delta, message) = connected_again_up_to_its_first_message();
    delta.grace_for_a_try_passes();

    message.let_go();

    let [replaced, reviews] = replaced("/repository");
    assert_eq!(
        delta.told_once(4),
        [not_connected(None), replaced, reviews, connected()]
    );
    assert_eq!(delta.answer("get_status", "/repository"), Ok(Value::Null));
}

#[test]
fn a_connection_made_again_within_its_grace_tells_the_window_nothing_of_the_machine() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(delta.told(), replaced("/repository"));
}

#[test]
fn a_try_whose_server_answered_is_not_told_as_not_connected_when_its_grace_runs_out() {
    let (delta, opening) = connected_again_up_to_its_second_repository();

    delta.grace_for_a_try_passes();
    let answer = delta.sent("get_status", json!({ "path": "tailnet://delta/a" }));
    opening.let_go();

    assert_eq!(answer.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    let ([replaced_a, _], [replaced_b, reviews]) = (replaced("/a"), replaced("/b"));
    assert_eq!(
        delta.told().split_off(1),
        [replaced_a, replaced_b, reviews, connected()]
    );
}

#[test]
fn a_first_try_at_a_machine_that_outlasts_its_grace_tells_the_window_nothing() {
    let delta = Delta::reachable();
    delta.goes_silent();
    let _answer = delta.asks_and_is_left_waiting("open_repo", "/repository");

    delta.grace_for_a_try_passes();

    assert_eq!(delta.told(), [] as [Value; 0]);
}

#[test]
fn a_try_the_window_asked_for_that_outlasts_its_grace_tells_the_window_nothing_more() {
    let (delta, _over) = tried_while_silent();

    delta.grace_for_a_try_passes();

    assert_eq!(delta.told().split_off(1), [] as [Value; 0]);
}

#[test]
fn the_grace_of_a_try_that_is_over_tells_the_window_nothing_of_the_try_made_after_it() {
    let delta = silent_while_connected_again();

    delta.grace_for_its_first_try_passes();

    assert_eq!(delta.told(), [] as [Value; 0]);
}

#[test]
fn a_question_about_a_machine_is_asked_on_its_connection_and_opens_no_repository() {
    let delta = Delta::reachable();

    let asked = delta.ask("recent_repositories");
    let answered = delta.answer("get_status", "/repository");

    assert_eq!((asked, answered), (Ok(Ok(Value::Null)), Ok(Value::Null)));
    assert_eq!(
        delta.heard(),
        ["connected", "recent_repositories", "get_status /repository"]
    );
}

#[test]
fn a_question_for_a_machine_that_cannot_be_reached_is_refused_with_why() {
    let delta = Delta::reachable();
    delta.stops_answering();

    let asked = delta.ask("recent_repositories");

    assert_eq!(
        asked,
        Err(Refused::Unreached {
            reason: Unreached::Other,
            why: NEVER_ANSWERED.into(),
        })
    );
}

#[test]
fn a_question_for_a_machine_that_is_lost_is_refused_as_lost_and_tries_nothing() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    let _ = delta.told_once(1);
    let tried = delta.heard().len();

    let asked = delta.ask("recent_repositories");

    assert_eq!(asked, Err(Refused::Lost));
    assert_eq!(delta.heard().len(), tried);
}
