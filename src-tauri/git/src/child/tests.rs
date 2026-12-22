use std::io::Read;
use std::process::{Command, Stdio};

use super::lead_own_session;

#[test]
fn a_child_leads_a_session_of_its_own() {
    let mut child = Command::new("/bin/cat");
    child.stdin(Stdio::piped()).stdout(Stdio::piped());

    lead_own_session(&mut child);
    let mut running = child.spawn().expect("cat starts");
    let pid = i32::try_from(running.id()).expect("a pid fits an i32");
    let session = unsafe { libc::getsid(pid) };
    drop(running.stdin.take());
    let mut rest = String::new();
    running
        .stdout
        .take()
        .expect("cat's output is piped")
        .read_to_string(&mut rest)
        .expect("cat's output is read to its end");
    running.wait().expect("cat ends");

    assert_eq!(session, pid);
}
