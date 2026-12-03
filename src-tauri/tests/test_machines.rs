//! What the viewing side sends a machine across the life and death of its connections.
//! The `ssh` here is a script that plays a server. One writes down each line it reads
//! and answers every command with nothing, except the one that makes it hang up and
//! the one for a commit message, and every request for an asset with three bytes. The
//! other keeps its answer until it has heard a beat, and a third answers with bytes
//! nothing asked for.
#![cfg(unix)]

use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::ipc::InvokeBody;
use tempfile::TempDir;
use trunk_git::error::TrunkError;
use trunk_lib::machines::{Answer, AssetRequest, Machines, Notice, Request, Settings};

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
    running: File,
    told: Arc<Told>,
    signs: Signs,
    _directory: TempDir,
}

/// Files a test makes to change what the script does from then on.
struct Signs {
    /// While this file is there the script refuses every connection, as `ssh` does
    /// for a machine that does not answer.
    away: PathBuf,
    /// While this file is there a connection ends as soon as it is made.
    brief: PathBuf,
}

/// What the window was told, and what wakes a test that waits to be told more.
#[derive(Default)]
struct Told {
    notices: Mutex<Vec<Value>>,
    more: Condvar,
}

/// What `ssh` writes when the machine it was asked for does not answer.
const SSH_GAVE_UP: &str = "ssh: connect to host delta port 22: Operation timed out";

impl Delta {
    fn reachable() -> Self {
        Self::served_by(|heard, _, signs| server_script(heard, signs))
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
        };
        let pipe = directory.path().join("running");
        let named = std::ffi::CString::new(pipe.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(named.as_ptr(), 0o600) }, 0);
        let running = File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&pipe)
            .unwrap();
        let ssh = directory.path().join("ssh");
        std::fs::write(&ssh, script(&heard, &pipe, &signs)).unwrap();
        std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let settings = Settings::from_environment(|variable| match variable {
            "TRUNK_SSH" => Some(ssh.to_str().unwrap().into()),
            "TRUNK_SERVER_BINARY" => Some("trunk".into()),
            _ => None,
        });

        Self {
            machines: Arc::new(Machines::new(settings)),
            heard,
            running,
            told: Arc::default(),
            signs,
            _directory: directory,
        }
    }

    /// What `command` answers for the repository at `path` on the machine.
    fn answer(&self, command: &str, path: &str) -> Answer {
        self.answer_to(command, json!({ "path": format!("ssh://delta{path}") }))
    }

    /// What hiding the ref `hidden` answers for the repository at `path` there.
    fn hide(&self, path: &str, hidden: &str) -> Answer {
        let arguments = json!({
            "path": format!("ssh://delta{path}"),
            "visibility": { "hiddenRefs": [hidden], "hiddenStashes": [] },
            "loaded": 200,
        });

        self.answer_to("set_ref_visibility", arguments)
    }

    fn answer_to(&self, command: &str, arguments: Value) -> Answer {
        let request = Request::of(command, &InvokeBody::Json(arguments)).unwrap();
        let (answered, answers) = mpsc::channel();

        let connecting = one_connection_at_a_time();
        self.machines.send(request, self.telling(), move |answer| {
            answered.send(answer).unwrap();
        });
        drop(connecting);

        answers
            .recv_timeout(DEADLINE)
            .expect("the command is answered")
    }

    /// What the window is served when it asks for `file` at HEAD in the repository at
    /// `path` on the machine: the bytes and their type.
    fn asset(&self, path: &str, file: &str) -> Result<(Vec<u8>, &'static str), Value> {
        let asset = AssetRequest::of(&format!(
            "trunk-asset://asset/?repo=ssh%3A%2F%2Fdelta{path}&rev=head&path={file}"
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

    /// The machine accepts connections again.
    fn answers_again(&self) {
        std::fs::remove_file(&self.signs.away).unwrap();
    }

    /// The window asks for one more try at connecting to the machine.
    fn reconnect(&self) {
        let connecting = one_connection_at_a_time();
        self.machines.reconnect("delta", self.telling());
        drop(connecting);
    }

    /// Returns once the script that held the pipe open has ended, which is when
    /// reading the pipe finds its end.
    fn wait_for_its_server_to_end(&self) {
        let mut running = self.running.try_clone().unwrap();
        assert_eq!(
            unsafe { libc::fcntl(running.as_raw_fd(), libc::F_SETFL, 0) },
            0
        );
        let (ended, end) = mpsc::channel();
        std::thread::spawn(move || ended.send(running.read(&mut [0])));

        let read = end.recv_timeout(DEADLINE).expect("the server is ended");

        assert_eq!(read.unwrap(), 0);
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

    let command = format!(
        "{} {}",
        sent["cmd"].as_str().unwrap(),
        sent["args"]["path"].as_str().unwrap()
    );
    let Some(hidden) = sent["args"]["visibility"]["hiddenRefs"].as_array() else {
        return command;
    };

    let hidden: Vec<&str> = hidden.iter().filter_map(Value::as_str).collect();
    format!("{command} hiding {}", hidden.join(" "))
}

/// The first message names a beat so rare that none falls due inside a test.
fn server_script(heard: &Path, signs: &Signs) -> String {
    format!(
        r#"#!/bin/sh
heard='{heard}'
if [ -e '{away}' ]; then
	echo refused >>"$heard"
	echo '{SSH_GAVE_UP}' >&2
	exit 255
fi
echo connected >>"$heard"
printf '\n__TRUNK_SERVE__\n{{"beatMs":3600000}}\n'
[ -e '{brief}' ] && exit 0
while read -r line; do
	printf '%s\n' "$line" >>"$heard"
	case "$line" in
	*'"{HANGS_UP}"'*) exit 0 ;;
	esac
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
        brief = signs.brief.display()
    )
}

/// A server that keeps the answer to a command until it has heard a beat. Its first
/// message names a beat every millisecond.
const BEAT_FIRST_SCRIPT: &str = r#"#!/bin/sh
printf '\n__TRUNK_SERVE__\n{"beatMs":1}\n'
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
"#;

/// A server that answers its first request with a raw reply to a request nothing
/// made, stating more bytes than any machine holds, and then goes on reading. It
/// holds the pipe at `running` open for as long as it runs.
fn unasked_script(running: &Path) -> String {
    format!(
        r#"#!/bin/sh
exec 3<>'{running}'
printf '\n__TRUNK_SERVE__\n{{"beatMs":3600000}}\n'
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

    assert_eq!(served, Err(not_open("ssh://delta/repository")));
    assert_eq!(delta.heard(), [] as [&str; 0]);
}

#[test]
fn an_asset_of_a_repository_the_window_closed_is_not_asked_for() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer("close_repo", "/repository").unwrap();

    let served = delta.asset("/repository", "logo.png");

    assert_eq!(served, Err(not_open("ssh://delta/repository")));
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
    json!({ "machine": "delta", "connected": true, "detail": null })
}

fn not_connected(said: Option<&str>) -> Value {
    json!({ "machine": "delta", "connected": false, "detail": said })
}

/// What the window is told when the repository at `path` has a new server: that its
/// server was replaced, and that the review store there may have been written.
fn replaced(path: &str) -> [Value; 2] {
    [
        json!({ "repo": format!("ssh://delta{path}"), "paths": [], "server_replaced": true }),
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
fn a_machine_that_stops_answering_is_told_as_not_connected_with_what_ssh_wrote() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();

    delta.answer(HANGS_UP, "/repository").unwrap_err();

    assert_eq!(delta.told_once(1), [not_connected(Some(SSH_GAVE_UP))]);
}

#[test]
fn a_command_for_a_machine_that_is_not_connected_is_rejected_where_it_is_made() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, machine_not_connected());
    assert_eq!(delta.told_once(1), [not_connected(Some(SSH_GAVE_UP))]);
    assert_eq!(delta.heard().split_off(3), ["refused"]);
}

#[test]
fn a_first_command_for_a_machine_that_does_not_answer_is_rejected_with_what_ssh_wrote() {
    let delta = Delta::reachable();
    delta.stops_answering();

    let answer = delta.answer("open_repo", "/repository");

    assert_eq!(answer, machine_unreachable(SSH_GAVE_UP));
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
            not_connected(Some(SSH_GAVE_UP)),
            not_connected(Some(SSH_GAVE_UP))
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
