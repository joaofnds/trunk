use std::os::fd::OwnedFd;

pub(super) fn pipe_without_close_on_exec() -> (OwnedFd, OwnedFd) {
    let mut ends = [0; 2];
    let made = unsafe { libc::pipe(ends.as_mut_ptr()) };
    assert_eq!(made, 0, "the pipe is made");

    unsafe {
        use std::os::fd::FromRawFd;
        (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1]))
    }
}
