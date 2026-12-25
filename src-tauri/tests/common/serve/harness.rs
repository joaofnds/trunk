use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::sync::mpsc::channel;

use super::listener::as_dscl_prints;
use super::server::{Directories, Server};
use super::viewer::Viewer;
use super::waiting::DEADLINE;
use crate::common::process::end;

/// A home directory and a review store no other test or program shares, and the
/// `trunk` processes that run under them.
pub(crate) struct ServeHarness {
    trunk: PathBuf,
    home: Arc<tempfile::TempDir>,
    data_dir: Option<Arc<tempfile::TempDir>>,
    login_shell: PathBuf,
    /// Whether a listener finds sharing's secret where Turn On writes it.
    pub(super) secret: bool,
    /// How many sessions a listener runs at once, when not as many as it would.
    pub(super) sessions_at_once: Option<usize>,
    /// Where the copy of `trunk` that only this harness runs is installed.
    installed: Option<Arc<tempfile::TempDir>>,
}

impl ServeHarness {
    /// `trunk` is the built binary, which only a test crate can name:
    /// `env!("CARGO_BIN_EXE_trunk")`.
    pub(crate) fn setup(trunk: &str) -> Self {
        Self {
            trunk: PathBuf::from(trunk),
            home: Arc::new(tempfile::tempdir().unwrap()),
            data_dir: Some(Arc::new(tempfile::tempdir().unwrap())),
            login_shell: PathBuf::from("/bin/sh"),
            secret: true,
            sessions_at_once: None,
            installed: None,
        }
    }

    /// Start each listener running no more than `count` sessions at once.
    #[must_use]
    pub(crate) const fn with_sessions_at_once(mut self, count: usize) -> Self {
        self.sessions_at_once = Some(count);
        self
    }

    /// Make each of `accounts` one a person signs in to on the listener's Mac, from
    /// now on.
    pub(crate) fn accounts_are(&self, accounts: &[&str]) {
        std::fs::write(self.accounts(), as_dscl_prints(accounts)).unwrap();
    }

    /// Make the listener's Mac fail to list its accounts, from now on.
    pub(crate) fn accounts_cannot_be_read(&self) {
        std::fs::remove_file(self.accounts()).unwrap();
    }

    pub(super) fn accounts(&self) -> PathBuf {
        self.home.path().join("accounts.plist")
    }

    /// Start each listener with no secret where Turn On writes it.
    #[must_use]
    pub(crate) const fn with_no_secret(mut self) -> Self {
        self.secret = false;
        self
    }

    /// Run a copy of the built `trunk` that only this harness runs, so that
    /// `update_trunk` can replace it.
    #[must_use]
    pub(crate) fn with_a_trunk_of_its_own(mut self) -> Self {
        let installed = tempfile::tempdir().unwrap();
        let trunk = installed.path().join("trunk");
        std::fs::copy(&self.trunk, &trunk).unwrap();
        self.trunk = trunk;
        self.installed = Some(Arc::new(installed));
        self
    }

    /// Put another program at the path of the `trunk` this harness runs, as an
    /// update does: a copy, renamed over it.
    pub(crate) fn update_trunk(&self) {
        let installed = self
            .installed
            .as_ref()
            .expect("the harness runs a trunk of its own");
        let updated = installed.path().join("trunk.new");
        std::fs::copy(&self.trunk, &updated).unwrap();
        std::fs::rename(&updated, &self.trunk).unwrap();
    }

    /// Leave the store where Trunk puts it under the home directory.
    pub(crate) fn with_the_store_under_home(mut self) -> Self {
        self.data_dir = None;
        self
    }

    /// Run `shell` where the server asks its user's login shell for the PATH.
    pub(crate) fn with_login_shell(mut self, shell: &Path) -> Self {
        self.login_shell = shell.to_path_buf();
        self
    }

    pub(crate) fn home(&self) -> &Path {
        self.home.path()
    }

    /// Start a server and read its first message.
    pub(crate) fn serve(&self) -> (Server, Viewer) {
        self.connect(self.trunk_command().arg("serve"))
    }

    /// Run `trunk` with `arguments` to its end.
    pub(crate) fn trunk(&self, arguments: &[&str]) -> Output {
        run_to_its_end(self.trunk_command().args(arguments))
    }

    /// Run `trunk review` with `arguments` to its end, from inside `repository`, as
    /// an agent on the server's machine does.
    pub(crate) fn trunk_review(&self, repository: &Path, arguments: &[&str]) -> Output {
        let mut command = self.trunk_command();
        run_to_its_end(
            command
                .current_dir(repository)
                .arg("review")
                .args(arguments),
        )
    }

    /// Start the server `command` runs and read its first message.
    fn connect(&self, command: &mut Command) -> (Server, Viewer) {
        let mut child = command
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("start trunk serve");
        let input = child.stdin.take().expect("the server's input is piped");
        let output = child.stdout.take().expect("the server's output is piped");
        let server = Server::watch(child, self.directories());
        let viewer = Viewer::connect(input, output);

        (server, viewer)
    }

    /// What a process started here runs under, kept for as long as it runs.
    pub(super) fn directories(&self) -> Directories {
        (self.home.clone(), self.data_dir.clone())
    }

    /// The store, in a directory of the harness's own.
    pub(super) fn store(&self) -> &Path {
        self.data_dir
            .as_ref()
            .expect("the store is the harness's own")
            .path()
    }

    pub(super) fn trunk_command(&self) -> Command {
        let mut command = Command::new(&self.trunk);
        self.on_this_machine(&mut command);
        command
    }

    /// Give `command` this harness's home and store, no display, and none of the
    /// developer's shell or git configuration.
    fn on_this_machine<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env("HOME", self.home.path())
            .env("SHELL", &self.login_shell)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        for unset in [
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XDG_DATA_HOME",
            "XDG_CONFIG_HOME",
            "GIT_EDITOR",
            "EDITOR",
            "VISUAL",
        ] {
            command.env_remove(unset);
        }
        match &self.data_dir {
            Some(data_dir) => command.env("TRUNK_DATA_DIR", data_dir.path()),
            None => command.env_remove("TRUNK_DATA_DIR"),
        }
    }
}

fn run_to_its_end(command: &mut Command) -> Output {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start trunk");
    let pid = child.id();
    let (done, collected) = channel();
    std::thread::spawn(move || done.send(child.wait_with_output()));

    collected.recv_timeout(DEADLINE).map_or_else(
        |_| {
            end(pid, libc::SIGKILL);
            panic!("{command:?} did not exit");
        },
        |output| output.expect("collect trunk's output"),
    )
}
