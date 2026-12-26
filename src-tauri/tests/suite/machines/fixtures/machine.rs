use serde_json::{Value, json};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;
use tauri::ipc::InvokeBody;
use tempfile::TempDir;
use trunk_lib::machines::{
    Answer, AssetRequest, Machines, Notice, Question, Refused, Request, Settings,
};

use crate::common::deadlines::Deadlines;
use crate::common::program::write_program;
use crate::machines::fixtures::notices::Told;
use crate::machines::fixtures::pipes::{Hold, KeptBack, read_to_its_end};
use crate::machines::fixtures::scripts::{BEAT_FIRST_SCRIPT, Signs, server_script, unasked_script};

pub(crate) const DEADLINE: Duration = Duration::from_mins(1);

/// Held while a connection may be made, so that the tests of this file start one
/// script at a time. A script started while another test's thread is making the
/// pipes of its own was seen to inherit them, on macOS, and it then holds that
/// test's output open after the script that wrote to it has ended, so the
/// connection never ends.
pub(crate) static ONE_CONNECTION_AT_A_TIME: Mutex<()> = Mutex::new(());

pub(crate) struct Delta {
    pub machines: Arc<Machines>,
    pub heard: PathBuf,
    pub running: Hold,
    pub told: Arc<Told>,
    pub signs: Signs,
    pub deadlines: Deadlines,
    pub _directory: TempDir,
}

impl Delta {
    pub(crate) fn reachable() -> Self {
        Self::served_by(server_script)
    }

    pub(crate) fn answering_only_after_a_beat() -> Self {
        Self::served_by(|_, _, _| BEAT_FIRST_SCRIPT.into())
    }

    pub(crate) fn answering_what_nothing_asked() -> Self {
        Self::served_by(|_, running, _| unasked_script(running))
    }

    pub(crate) fn served_by(script: impl Fn(&Path, &Path, &Signs) -> String) -> Self {
        let directory = TempDir::new().unwrap();
        let heard = directory.path().join("heard");
        let signs = Signs {
            away: directory.path().join("away"),
            brief: directory.path().join("brief"),
            silent: directory.path().join("silent"),
            held: Hold::at(directory.path().join("held")),
            kept_back: directory.path().join("kept-back"),
            late: directory.path().join("late"),
            stuck: directory.path().join("stuck"),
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

    pub(crate) fn answer(&self, command: &str, path: &str) -> Answer {
        self.answer_to(command, json!({ "path": format!("tailnet://delta{path}") }))
    }

    pub(crate) fn hide(&self, path: &str, hidden: &str) -> Answer {
        let arguments = json!({
            "path": format!("tailnet://delta{path}"),
            "visibility": { "hiddenRefs": [hidden], "hiddenStashes": [] },
            "loaded": 200,
        });

        self.answer_to("set_ref_visibility", arguments)
    }

    pub(crate) fn answer_to(&self, command: &str, arguments: Value) -> Answer {
        let connecting = one_connection_at_a_time();
        let answer = self
            .sent(command, arguments)
            .recv_timeout(DEADLINE)
            .expect("the command is answered");
        drop(connecting);

        answer
    }

    pub(crate) fn sent(&self, command: &str, arguments: Value) -> mpsc::Receiver<Answer> {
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

    pub(crate) fn ask(&self, command: &str) -> Result<Answer, Refused> {
        let connecting = one_connection_at_a_time();
        let (answered, answers) = mpsc::channel();
        let asked = self.machines.ask(
            Question {
                machine: "delta",
                command,
                arguments: serde_json::Map::new(),
            },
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

    pub(crate) fn asks_and_is_left_waiting(
        &self,
        command: &str,
        path: &str,
    ) -> mpsc::Receiver<Answer> {
        let connecting = one_connection_at_a_time();
        let answers = self.sent(command, json!({ "path": format!("tailnet://delta{path}") }));
        self.wait_for_its_server_to_be_silent();
        drop(connecting);

        answers
    }

    pub(crate) fn asset(&self, path: &str, file: &str) -> Result<(Vec<u8>, &'static str), Value> {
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

    pub(crate) fn telling(&self) -> impl Fn(Notice) + Send + Sync + 'static {
        let told = Arc::clone(&self.told);

        move |notice| {
            let carried = match notice {
                Notice::Repository(change) => serde_json::to_value(change).unwrap(),
                Notice::Reviews => Value::Null,
                Notice::Machine(link) => serde_json::to_value(link).unwrap(),
            };
            told.notices.lock().unwrap().push(carried);
            told.more.notify_all();
        }
    }

    pub(crate) fn stops_answering(&self) {
        std::fs::write(&self.signs.away, "").unwrap();
    }

    pub(crate) fn ends_each_connection_once_made(&self) {
        std::fs::write(&self.signs.brief, "").unwrap();
    }

    pub(crate) fn answers_again(&self) {
        std::fs::remove_file(&self.signs.away).unwrap();
        if self.signs.silent.exists() {
            std::fs::remove_file(&self.signs.silent).unwrap();
        }
    }

    pub(crate) fn goes_silent(&self) {
        std::fs::write(&self.signs.silent, "delta").unwrap();
    }

    pub(crate) fn reconnect(&self) {
        let connecting = one_connection_at_a_time();
        self.tried_again()
            .recv_timeout(DEADLINE)
            .expect("the try is over");
        drop(connecting);
    }

    pub(crate) fn reconnects_and_is_left_waiting(&self) -> mpsc::Receiver<()> {
        let connecting = one_connection_at_a_time();
        let over = self.tried_again();
        self.wait_for_its_server_to_be_silent();
        drop(connecting);

        over
    }

    pub(crate) fn reconnect_stops_unexpectedly(&self) {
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

    pub(crate) fn tried_again(&self) -> mpsc::Receiver<()> {
        let (machines, tell) = (Arc::clone(&self.machines), self.telling());
        let (tried, over) = mpsc::channel();

        std::thread::spawn(move || {
            machines.reconnect("delta", tell);
            let _ = tried.send(());
        });

        over
    }

    pub(crate) fn wait_for_its_server_to_be_silent(&self) {
        self.signs.held.read_once_a_script_writes();
    }

    pub(crate) fn keeps_back_the_opening_of(&self, path: &str) {
        std::fs::write(&self.signs.kept_back, path).unwrap();
    }

    pub(crate) fn never_finishes_the_opening_of(&self, path: &str) {
        std::fs::write(&self.signs.stuck, path).unwrap();
    }

    pub(crate) fn finishes_the_opening_at_its_next_command(&self) {
        std::fs::remove_file(&self.signs.stuck).unwrap();
    }

    pub(crate) fn keeps_back_its_first_message(&self) {
        std::fs::write(&self.signs.late, "").unwrap();
    }

    pub(crate) fn wait_for_its_first_message_to_be_kept_back(&self) -> KeptBack {
        self.signs.keeping.kept_back()
    }

    pub(crate) fn asks_and_the_first_message_is_kept_back(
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

    pub(crate) fn reconnects_up_to_the_opening_kept_back(&self) -> KeptBack {
        let connecting = one_connection_at_a_time();
        let _over = self.tried_again();
        let kept = self.signs.keeping.kept_back();
        drop(connecting);

        kept
    }

    pub(crate) fn grace_for_a_try_passes(&self) {
        self.deadlines.grace_passes();
    }

    pub(crate) fn grace_for_its_first_try_passes(&self) {
        self.deadlines.grace_passes_for_the_first(1);
    }

    pub(crate) fn silence_passes(&self) {
        self.deadlines.silence_passes();
    }

    pub(crate) fn time_for_an_opening_passes(&self) {
        self.deadlines.opening_passes();
    }

    pub(crate) fn time_for_a_try_passes(&self) {
        self.deadlines.pass();
    }

    pub(crate) fn wait_for_its_server_to_end(&self) {
        let running = self.running.reading.try_clone().unwrap();
        assert_eq!(
            unsafe { libc::fcntl(running.as_raw_fd(), libc::F_SETFL, 0) },
            0
        );

        let read = read_to_its_end(&self.running.pipe, running);

        assert_eq!(read, 0);
    }

    pub(crate) fn told(&self) -> Vec<Value> {
        self.told.notices.lock().unwrap().clone()
    }

    pub(crate) fn told_once(&self, count: usize) -> Vec<Value> {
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

    pub(crate) fn heard(&self) -> Vec<String> {
        std::fs::read_to_string(&self.heard)
            .unwrap_or_default()
            .lines()
            .map(|line| {
                serde_json::from_str::<Value>(line).map_or_else(|_| line.into(), |sent| said(&sent))
            })
            .collect()
    }
}

pub(crate) const NEVER_ANSWERED: &str = "the connection ended before its server answered";

pub(crate) fn program_at(path: PathBuf, script: &str) -> PathBuf {
    write_program(&path, script);

    path
}

pub(crate) fn one_connection_at_a_time() -> MutexGuard<'static, ()> {
    ONE_CONNECTION_AT_A_TIME
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn said(sent: &Value) -> String {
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
