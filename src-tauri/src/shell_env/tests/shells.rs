use std::path::Path;

use trunk_git::test_repo::{make_fifo, write_program};

pub(super) fn shell(body: &str) -> (tempfile::TempDir, String) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("shell.sh");
    write_program(&path, &format!("#!/bin/sh\n{body}\n"));
    let path = path.to_str().unwrap().to_owned();

    (directory, path)
}

pub(super) struct HungShell {
    pub(super) _directory: tempfile::TempDir,
    pub(super) path: String,
    opening: std::thread::JoinHandle<std::fs::File>,
}

impl HungShell {
    pub(super) fn install() -> Self {
        let (directory, path) = shell("exec 3>\"$0.alive\"\nsleep 86400 &\necho started >&3\nwait");
        let alive = format!("{path}.alive");
        make_fifo(Path::new(&alive));

        Self {
            _directory: directory,
            path,
            opening: std::thread::spawn(move || std::fs::File::open(alive).unwrap()),
        }
    }

    pub(super) fn wait_until_started(self) -> StartedShell {
        let mut alive = std::io::BufReader::new(self.opening.join().unwrap());
        std::io::BufRead::read_line(&mut alive, &mut String::new()).unwrap();

        StartedShell { alive }
    }
}

pub(super) struct StartedShell {
    alive: std::io::BufReader<std::fs::File>,
}

impl StartedShell {
    pub(super) fn wait_until_gone_with_its_job(mut self) {
        std::io::Read::read_to_end(&mut self.alive, &mut Vec::new()).unwrap();
    }
}
