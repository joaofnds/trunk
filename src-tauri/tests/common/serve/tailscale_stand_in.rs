use std::path::{Path, PathBuf};

use super::waiting::before_the_deadline;
use crate::common::fifo::make_fifo;
use crate::common::program::write_program;

/// What the Tailscale client on the server's machine says: delta, signed in as
/// `ada@example.com`.
pub(super) const DELTA_STATUS: &str = r#"{
  "BackendState": "Running",
  "Self": {
    "UserID": 7,
    "DNSName": "delta.tail1234.ts.net.",
    "TailscaleIPs": ["100.111.161.6", "fd7a:115c:a1e0::f135:a107"]
  },
  "User": { "7": { "LoginName": "ada@example.com" } },
  "CurrentTailnet": { "MagicDNSSuffix": "tail1234.ts.net" }
}"#;

/// The Tailscale client a listener asks how its machine stands, which says
/// `DELTA_STATUS`, counts each time it is asked, and fails or waits when told to.
pub(crate) struct TailscaleStandIn {
    files: PathBuf,
}

impl TailscaleStandIn {
    pub(super) fn install(under: &Path) -> Self {
        let files = under.join("tailscale-stand-in");
        std::fs::create_dir_all(&files).unwrap();
        let stand_in = Self { files };
        std::fs::write(stand_in.file("status.json"), DELTA_STATUS).unwrap();
        for fifo in ["asked", "let-go"] {
            make_fifo(&stand_in.file(fifo));
        }
        let script = format!(
            "#!/bin/sh\necho >> '{count}'\n[ -e '{fails}' ] && exit 1\nif [ -e '{held}' ]; then echo > '{asked}'; read line < '{let_go}'; fi\ncat '{status}'\n",
            count = stand_in.file("count").display(),
            fails = stand_in.file("fails").display(),
            held = stand_in.file("held").display(),
            asked = stand_in.file("asked").display(),
            let_go = stand_in.file("let-go").display(),
            status = stand_in.file("status.json").display(),
        );
        write_program(&stand_in.program(), &script);

        stand_in
    }

    pub(super) fn program(&self) -> PathBuf {
        self.file("tailscale")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.files.join(name)
    }

    /// Have every status asked for from now on fail.
    pub(crate) fn fail(&self) {
        std::fs::write(self.file("fails"), "").unwrap();
    }

    /// Have the next status asked for wait until `let_go`.
    pub(crate) fn hold(&self) {
        std::fs::write(self.file("held"), "").unwrap();
    }

    /// Returns once a status held has been asked for.
    pub(crate) fn wait_until_asked(&self) {
        let asked = self.file("asked");
        before_the_deadline(
            "the listener asks Tailscale how its machine stands",
            move || std::fs::read(asked),
        )
        .unwrap();
    }

    /// Let the status held answer, and answer at once from then on.
    pub(crate) fn let_go(&self) {
        std::fs::remove_file(self.file("held")).unwrap();
        let let_go = self.file("let-go");
        before_the_deadline("the held status takes its answer", move || {
            std::fs::write(let_go, "\n")
        })
        .unwrap();
    }

    /// How many times the listener has asked how its machine stands.
    pub(crate) fn times_asked(&self) -> usize {
        std::fs::read_to_string(self.file("count")).map_or(0, |count| count.lines().count())
    }
}
