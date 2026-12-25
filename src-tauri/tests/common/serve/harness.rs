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

pub(crate) struct ServeHarness {
    trunk: PathBuf,
    home: Arc<tempfile::TempDir>,
    data_dir: Option<Arc<tempfile::TempDir>>,
    login_shell: PathBuf,
    pub(super) secret: bool,
    pub(super) sessions_at_once: Option<usize>,
    installed: Option<Arc<tempfile::TempDir>>,
}

impl ServeHarness {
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

    #[must_use]
    pub(crate) const fn with_sessions_at_once(mut self, count: usize) -> Self {
        self.sessions_at_once = Some(count);
        self
    }

    pub(crate) fn accounts_are(&self, accounts: &[&str]) {
        std::fs::write(self.accounts(), as_dscl_prints(accounts)).unwrap();
    }

    pub(crate) fn accounts_cannot_be_read(&self) {
        std::fs::remove_file(self.accounts()).unwrap();
    }

    pub(super) fn accounts(&self) -> PathBuf {
        self.home.path().join("accounts.plist")
    }

    #[must_use]
    pub(crate) const fn with_no_secret(mut self) -> Self {
        self.secret = false;
        self
    }

    #[must_use]
    pub(crate) fn with_a_trunk_of_its_own(mut self) -> Self {
        let installed = tempfile::tempdir().unwrap();
        let trunk = installed.path().join("trunk");
        std::fs::copy(&self.trunk, &trunk).unwrap();
        self.trunk = trunk;
        self.installed = Some(Arc::new(installed));
        self
    }

    pub(crate) fn update_trunk(&self) {
        let installed = self
            .installed
            .as_ref()
            .expect("the harness runs a trunk of its own");
        let updated = installed.path().join("trunk.new");
        std::fs::copy(&self.trunk, &updated).unwrap();
        std::fs::rename(&updated, &self.trunk).unwrap();
    }

    pub(crate) fn with_the_store_under_home(mut self) -> Self {
        self.data_dir = None;
        self
    }

    pub(crate) fn with_login_shell(mut self, shell: &Path) -> Self {
        self.login_shell = shell.to_path_buf();
        self
    }

    pub(crate) fn home(&self) -> &Path {
        self.home.path()
    }

    pub(crate) fn serve(&self) -> (Server, Viewer) {
        self.connect(self.trunk_command().arg("serve"))
    }

    pub(crate) fn trunk(&self, arguments: &[&str]) -> Output {
        run_to_its_end(self.trunk_command().args(arguments))
    }

    pub(crate) fn trunk_review(&self, repository: &Path, arguments: &[&str]) -> Output {
        let mut command = self.trunk_command();
        run_to_its_end(
            command
                .current_dir(repository)
                .arg("review")
                .args(arguments),
        )
    }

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

    pub(super) fn directories(&self) -> Directories {
        (self.home.clone(), self.data_dir.clone())
    }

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
