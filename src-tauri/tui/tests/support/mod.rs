use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, ExitStatus};

use git2::{Repository, Signature, Time};
use pty_process::Size;
use pty_process::blocking::{Command, Pty};
use rustix::io::Errno;
use rustix::process::{Pid, Signal, kill_process, kill_process_group};
use rustix::termios::{
    ControlModes, InputModes, LocalModes, OutputModes, SpecialCodeIndex, tcgetattr,
};
use tempfile::TempDir;

pub(crate) const ENTERS_ITS_SCREEN: &str = "\x1b[?1049h";
pub(crate) const LEAVES_ITS_SCREEN: &str = "\x1b[?1049l";
pub(crate) const SHOWS_THE_CURSOR: &str = "\x1b[?25h";
const EDITOR_OPEN: &str = "editor-open";
const FILE: &str = "notes.txt";

#[derive(Clone, Copy)]
pub(crate) enum Editor {
    Tidy,
    LeavingEchoOff,
}

impl Editor {
    fn script(self) -> String {
        let first = match self {
            Self::Tidy => "",
            Self::LeavingEchoOff => "stty -echo\n",
        };

        format!("#!/bin/sh\n{first}printf '{EDITOR_OPEN}\\n'\nread line\n")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Settings {
    input: InputModes,
    output: OutputModes,
    control: ControlModes,
    local: LocalModes,
    fewest_bytes_a_read_waits_for: u8,
    tenths_a_read_waits: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Waited {
    Drawn,
    Ended(ExitStatus),
}

pub(crate) struct TerminalApp {
    terminal: Pty,
    app: Child,
    written: Vec<u8>,
    waited_past: usize,
    ended: Option<ExitStatus>,
    before: Settings,
    _dir: TempDir,
}

impl TerminalApp {
    pub(crate) fn setup(editor: Editor) -> Self {
        let dir = TempDir::new().unwrap();
        let repo = dir.path().join("repo");
        commit_a_file(&repo);
        let script = dir.path().join("editor");
        fs::write(&script, editor.script()).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let (terminal, pts) = pty_process::blocking::open().unwrap();
        terminal.resize(Size::new(24, 100)).unwrap();
        let before = settings_of(&terminal);

        let app = Command::new(env!("CARGO_BIN_EXE_trunk-tui"))
            .arg(&repo)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("TERM", "xterm-256color")
            .env("TRUNK_TUI_GLYPHS", "box")
            .env("GIT_EDITOR", &script)
            .spawn(pts)
            .unwrap();
        let mut started = Self {
            terminal,
            app,
            written: Vec::new(),
            waited_past: 0,
            ended: None,
            before,
            _dir: dir,
        };
        started.must_draw(ENTERS_ITS_SCREEN, "took the terminal");

        started
    }

    pub(crate) const fn settings_before_it_started(&self) -> Settings {
        self.before
    }

    pub(crate) fn terminal_settings(&self) -> Settings {
        settings_of(&self.terminal)
    }

    pub(crate) fn press(&mut self, keys: &str) {
        self.terminal.write_all(keys.as_bytes()).unwrap();
    }

    pub(crate) fn open_the_file_in_the_editor(&mut self) -> Vec<u8> {
        self.press("\re");
        let from = self.waited_past;
        self.must_draw(EDITOR_OPEN, "opened the editor");

        self.written[from..self.waited_past].to_vec()
    }

    pub(crate) fn type_into_the_editor(&mut self, text: &str) {
        self.press(text);
    }

    pub(crate) fn close_the_editor(&mut self) -> Vec<u8> {
        self.type_into_the_editor("done\n");
        self.wait_for_the_terminal_back()
    }

    pub(crate) fn wait_for_the_terminal_back(&mut self) -> Vec<u8> {
        let from = self.waited_past;
        self.must_draw(FILE, "drew its panes again");

        self.written[from..self.waited_past].to_vec()
    }

    pub(crate) fn wait_for_the_panes(&mut self) -> Waited {
        self.wait_for(FILE)
    }

    fn wait_for(&mut self, text: &str) -> Waited {
        loop {
            let unread = &self.written[self.waited_past..];
            if let Some(at) = position(unread, text) {
                self.waited_past += at + text.len();
                return Waited::Drawn;
            }

            if !self.read_more() {
                return Waited::Ended(self.ended_with());
            }
        }
    }

    pub(crate) fn interrupt(&self) {
        kill_process(Pid::from_child(&self.app), Signal::INT).unwrap();
    }

    pub(crate) fn quit(&mut self) {
        self.press("Q");
        self.ended_with();
    }

    pub(crate) fn ended_with(&mut self) -> ExitStatus {
        while self.read_more() {}
        self.reap()
    }

    /// Waits for the app to end, once the terminal has closed: an app that has written
    /// output nobody has read does not finish ending.
    fn reap(&mut self) -> ExitStatus {
        if let Some(status) = self.ended {
            return status;
        }

        let status = self.app.wait().unwrap();
        self.ended = Some(status);

        status
    }

    fn must_draw(&mut self, text: &str, done: &str) {
        if let Waited::Ended(status) = self.wait_for(text) {
            panic!("the app ended, {status}, before it {done}");
        }
    }

    fn read_more(&mut self) -> bool {
        self.try_read_more()
            .unwrap_or_else(|error| panic!("the terminal would not read: {error}"))
    }

    fn try_read_more(&mut self) -> io::Result<bool> {
        let mut chunk = [0; 4096];
        match self.terminal.read(&mut chunk) {
            Ok(0) => Ok(false),
            Ok(read) => {
                self.written.extend_from_slice(&chunk[..read]);
                Ok(true)
            }
            Err(error) if error.raw_os_error() == Some(Errno::IO.raw_os_error()) => Ok(false),
            Err(error) if error.kind() == ErrorKind::Interrupted => Ok(true),
            Err(error) => Err(error),
        }
    }
}

impl Drop for TerminalApp {
    fn drop(&mut self) {
        if self.ended.is_some() {
            return;
        }

        let _ = kill_process_group(Pid::from_child(&self.app), Signal::KILL);
        while self.try_read_more().unwrap_or(false) {}
        self.reap();
    }
}

pub(crate) fn includes(written: &[u8], sequence: &str) -> bool {
    position(written, sequence).is_some()
}

fn position(written: &[u8], text: &str) -> Option<usize> {
    written
        .windows(text.len())
        .position(|window| window == text.as_bytes())
}

fn settings_of(terminal: &Pty) -> Settings {
    let termios = tcgetattr(terminal).unwrap();

    Settings {
        input: termios.input_modes,
        output: termios.output_modes,
        control: termios.control_modes,
        local: termios.local_modes,
        fewest_bytes_a_read_waits_for: termios.special_codes[SpecialCodeIndex::VMIN],
        tenths_a_read_waits: termios.special_codes[SpecialCodeIndex::VTIME],
    }
}

fn commit_a_file(path: &Path) {
    let repo = Repository::init(path).unwrap();
    fs::write(path.join(FILE), "a note\n").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(FILE)).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::new(
        "Ada Lovelace",
        "ada@example.invalid",
        &Time::new(90_000, 60),
    )
    .unwrap();

    repo.commit(Some("HEAD"), &author, &author, "add notes", &tree, &[])
        .unwrap();
}
