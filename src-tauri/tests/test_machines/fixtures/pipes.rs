use std::fs::File;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;

use crate::fixtures::machine::DEADLINE;

/// A pipe a script holds open, or waits at by writing more to it than it takes. Its
/// reading end is held for as long as the test runs, so a script never waits to open
/// it, where it could wait for ever, and every script waiting to write is ended when
/// the test is, however that comes about. Of two scripts waiting to read a pipe, one
/// may never see the writing end go.
pub struct Hold {
    pub pipe: PathBuf,
    pub reading: File,
}

impl Hold {
    pub fn at(path: PathBuf) -> Self {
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
    pub fn read_once_a_script_writes(&self) -> File {
        let pipe = self.pipe.clone();
        let (opened, open) = mpsc::channel();
        std::thread::spawn(move || opened.send(File::open(pipe)));

        open.recv_timeout(DEADLINE)
            .expect("a script writes to the pipe")
            .unwrap()
    }

    /// What a script keeps back at the pipe, once it has come that far.
    pub fn kept_back(&self) -> KeptBack {
        KeptBack {
            pipe: self.pipe.clone(),
            reading: self.read_once_a_script_writes(),
        }
    }
}

/// What a script keeps back, its first message or its answer to an opening, for as
/// long as this is held.
pub struct KeptBack {
    pub pipe: PathBuf,
    pub reading: File,
}

impl KeptBack {
    /// The script says what it kept back, having written all it had to write here.
    pub fn let_go(self) {
        read_to_its_end(&self.pipe, self.reading);
    }
}

/// How many bytes `reading` took from `pipe` until nothing held it open to write.
///
/// # Panics
///
/// Panics with every process that has `pipe` open when its end does not come.
pub fn read_to_its_end(pipe: &Path, mut reading: File) -> usize {
    let (ended, end) = mpsc::channel();
    std::thread::spawn(move || ended.send(reading.read_to_end(&mut Vec::new())));

    end.recv_timeout(DEADLINE)
        .unwrap_or_else(|_| panic!("the pipe is still open in:\n{}", holders_of(pipe)))
        .unwrap()
}

/// Every process that has `pipe` open, as `lsof` lists them. All open files are
/// listed and searched because `lsof` finds none when it is asked for a pipe by path.
pub fn holders_of(pipe: &Path) -> String {
    let pipe = pipe.canonicalize().unwrap();
    let listed = Command::new("lsof").arg("-nPw").output().unwrap();

    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter(|open| open.contains(pipe.to_str().unwrap()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A new pipe at `path`.
pub fn pipe_at(path: PathBuf) -> PathBuf {
    let named = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(named.as_ptr(), 0o600) }, 0);

    path
}
