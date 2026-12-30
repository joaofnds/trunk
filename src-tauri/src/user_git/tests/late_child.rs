use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::Command;

use crate::user_git::UserGit;

/// A git that starts a child once it is told to stop, so the child never hears it. A real
/// git does the same when it is told while it forks, since it holds signals back meanwhile.
pub(in crate::user_git) fn starting_a_late_child() -> (UserGit, HeldOpen) {
    let (theirs, mut ours) = UnixStream::pair().unwrap();
    ours.write_all(b"running\n").unwrap();
    let mut git = UserGit(Command::new("sh"));
    git.args(["-c", "exec 3<&0; trap 'cat <&3 >&3 &' TERM; cat <&3 >&3"]);
    git.0.stdin(OwnedFd::from(theirs));

    (git, HeldOpen(BufReader::new(ours)))
}

/// Our end of a stream that git and its child hold the other end of.
pub(in crate::user_git) struct HeldOpen(BufReader<UnixStream>);

impl HeldOpen {
    pub(in crate::user_git) fn wait_until_running(&mut self) {
        let mut line = String::new();
        self.0.read_line(&mut line).unwrap();
        assert_eq!(line, "running\n");
    }

    pub(in crate::user_git) fn wait_until_all_ended(mut self) {
        self.0.read_to_end(&mut Vec::new()).unwrap();
    }
}
