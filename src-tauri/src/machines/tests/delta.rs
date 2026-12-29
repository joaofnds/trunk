use std::sync::{Arc, Mutex, mpsc};

use serde_json::{Value, json};
use tauri::ipc::InvokeBody;

use trunk_git::test_repo::write_program;

use crate::machines::connection::Connection;
use crate::machines::deadline::Deadline;
use crate::machines::notice::{Notice, Tell};
use crate::machines::reach::Settings;
use crate::machines::reached::{Reached, Standing};
use crate::machines::request::Request;
use crate::machines::{Answer, Machines};

const NEVER_ANSWERED: &str = "the connection ended before its server answered";

pub(super) fn request(command: &str) -> Request {
    let arguments = json!({ "path": "tailnet://delta/repository" });

    Request::of(command, &InvokeBody::Json(arguments)).unwrap()
}

pub(super) struct DeltaNotAnswering {
    pub(super) machines: Machines,
    pub(super) tries: std::path::PathBuf,
    pub(super) told: Arc<Mutex<Vec<Value>>>,
    _directory: tempfile::TempDir,
}

impl DeltaNotAnswering {
    pub(super) fn just_ended() -> Self {
        let delta = Self::never_reached();
        let ended = Reached {
            standing: Standing::Connected {
                connection: Arc::new(Connection::ended()),
                unused: false,
            },
            ..Reached::default()
        };
        ended.open.keep(&request("open_repo"));
        delta
            .machines
            .connections
            .reached
            .lock()
            .unwrap()
            .insert("delta".into(), ended);

        delta
    }

    pub(super) fn never_reached() -> Self {
        let directory = tempfile::TempDir::new().unwrap();
        let tries = directory.path().join("tries");
        let script = directory.path().join("delta");
        write_program(
            &script,
            &format!("#!/bin/sh\necho tried >>'{}'\nexit 1\n", tries.display()),
        );
        let settings = Settings::program(script);

        Self {
            machines: Machines::new(Some(settings), Deadline::told_by(drop)),
            tries,
            told: Arc::default(),
            _directory: directory,
        }
    }

    pub(super) fn answer(&self, command: &str) -> Answer {
        let (answered, answers) = mpsc::channel();

        self.machines
            .send(request(command), self.telling(), move |answer| {
                answered.send(answer).unwrap();
            });

        answers.recv().unwrap()
    }

    fn telling(&self) -> impl Fn(Notice) + Send + Sync + 'static {
        let told = Arc::clone(&self.told);

        move |notice| {
            let carried = match notice {
                Notice::Repository(change) => serde_json::to_value(change).unwrap(),
                Notice::Reviews => Value::Null,
                Notice::Machine(link) => serde_json::to_value(link).unwrap(),
            };
            told.lock().unwrap().push(carried);
        }
    }

    pub(super) fn its_end_is_acted_on(&self) {
        let tell = Tell::new(self.telling());
        self.machines.connections.replace("delta", &tell);
    }

    pub(super) fn told(&self) -> Vec<Value> {
        self.told.lock().unwrap().clone()
    }

    pub(super) fn tries(&self) -> usize {
        std::fs::read_to_string(&self.tries)
            .unwrap_or_default()
            .lines()
            .count()
    }
}

pub(super) fn told_not_connected() -> Value {
    json!({ "machine": "delta", "connected": false, "reason": NEVER_ANSWERED, "needs_a_change": false })
}
