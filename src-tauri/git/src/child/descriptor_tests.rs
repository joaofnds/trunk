use std::os::fd::{AsRawFd, OwnedFd};

use super::command;

fn pipe_without_close_on_exec() -> (OwnedFd, OwnedFd) {
    let mut ends = [0; 2];
    let made = unsafe { libc::pipe(ends.as_mut_ptr()) };
    assert_eq!(made, 0, "the pipe is made");

    unsafe {
        use std::os::fd::FromRawFd;
        (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1]))
    }
}

#[test]
fn a_child_holds_no_descriptor_trunk_left_open_across_exec() {
    let (_read, write) = pipe_without_close_on_exec();
    let mut child = command("/bin/sh");
    child.args([
        "-c",
        &format!(
            "test -e /dev/fd/{} && echo held || echo free",
            write.as_raw_fd()
        ),
    ]);

    let said = child.output().expect("the shell runs");

    assert_eq!(String::from_utf8_lossy(&said.stdout), "free\n");
}

#[test]
fn a_child_holds_no_descriptor_trunk_left_open_when_trunk_holds_more_than_it_lists_at_once() {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut limit) };
    limit.rlim_cur = limit.rlim_max.min(4096);
    assert_eq!(
        unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const limit) },
        0
    );
    let pipes: Vec<_> = (0..1100).map(|_| pipe_without_close_on_exec()).collect();
    let (_, last) = pipes.last().expect("the pipes are made");
    let mut child = command("/bin/sh");
    child.args([
        "-c",
        &format!(
            "test -e /dev/fd/{} && echo held || echo free",
            last.as_raw_fd()
        ),
    ]);

    let said = child.output().expect("the shell runs");

    assert_eq!(String::from_utf8_lossy(&said.stdout), "free\n");
}
