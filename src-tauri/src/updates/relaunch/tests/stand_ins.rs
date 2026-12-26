use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

use crate::updates::relaunch::Relaunch;

const PROGRAM: &str = "Trunk.app/Contents/MacOS/trunk";

/// A Mac where the old copy ends, and later leaves the list Launch Services keeps, after a
/// number of pauses. The old copy is no child of the test, which would have to reap it.
pub(super) struct StandIns {
    folder: tempfile::TempDir,
    old_copy: String,
}

impl StandIns {
    pub(super) fn with_the_old_copy_running_for(pauses: usize) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let started = Command::new("/bin/sh")
            .args(["-c", "tail -f /dev/null >/dev/null 2>&1 & echo $!"])
            .output()
            .unwrap();
        let old_copy = String::from_utf8(started.stdout).unwrap().trim().to_owned();
        let mac = Self { folder, old_copy };
        fs::create_dir_all(mac.file(PROGRAM).parent().unwrap()).unwrap();
        let old_copy = &mac.old_copy;

        mac.write("running", &"pause\n".repeat(pauses));
        mac.write("listed", "");
        mac.program(
            "lookup",
            &format!(r#"[ "$*" = "find pid={old_copy}" ] && head -1 listed"#),
        );
        mac.program(
            "pause",
            &format!(
                "if [ -s running ]; then sed -i '' 1d running; else sed -i '' 1d listed; fi
                 [ -s running ] || kill {old_copy}
                 while [ ! -s running ] && kill -0 {old_copy}; do :; done"
            ),
        );
        mac.program(
            "open",
            &format!(
                r#"kill -0 {old_copy} && state=running || state=ended
                echo "$1 ${{2#"$PWD/"}}, old copy $state, still listed: $(grep -c . listed)" > opened
                ps -o pgid= -p $$ | tr -d ' ' > group"#
            ),
        );

        mac
    }

    pub(super) fn listing_it_for(self, pauses: usize) -> Self {
        self.write("listed", &"ASN:0x0-0x1:\n".repeat(pauses));

        self
    }

    pub(super) fn failing_to_open(self) -> Self {
        self.program("open", "exit 1");
        self.program(PROGRAM, "echo started on its own > opened");

        self
    }

    pub(super) fn relaunch(&self, lookups: u32) -> Relaunched {
        let mut waiting = Relaunch {
            lookup: &self.file("lookup"),
            pause: &self.file("pause"),
            open: &self.file("open"),
            lookups,
        }
        .after(self.old_copy.parse().unwrap(), &self.file(PROGRAM))
        .unwrap();
        let shell = waiting.id();
        waiting.wait().unwrap();

        Relaunched {
            opened: self.read("opened"),
            in_a_group_of_its_own: self.read("group") == format!("{shell}\n"),
        }
    }

    fn program(&self, name: &str, body: &str) {
        let folder = self.folder.path().display();
        self.write(name, &format!("#!/bin/sh\ncd '{folder}'\n{body}\n"));
        fs::set_permissions(self.file(name), fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn write(&self, name: &str, contents: &str) {
        fs::write(self.file(name), contents).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.file(name)).unwrap_or_default()
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }
}

impl Drop for StandIns {
    fn drop(&mut self) {
        let _ = Command::new("/bin/kill").arg(&self.old_copy).output();
    }
}

pub(super) struct Relaunched {
    pub(super) opened: String,
    pub(super) in_a_group_of_its_own: bool,
}
