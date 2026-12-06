//! How a program Trunk starts is set apart from Trunk itself.
//!
//! Every program Trunk starts is made with [`command`], and the
//! machine-hygiene check refuses a `Command::new` anywhere else in the
//! application's shipped code.

#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::process::Command;

/// A command for `program` whose child holds no descriptor of Trunk's beyond
/// its standard input, output and error once it runs its program.
///
/// On macOS the standard library makes a pipe and only then marks it
/// close-on-exec, so a child started by another thread between the two is born
/// holding it. A child that outlives what the pipe served, such as what a
/// commit hook leaves running, then keeps its reader from ever seeing its end.
#[cfg(target_os = "macos")]
#[must_use]
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    let table = unsafe { libc::getdtablesize() };
    // SAFETY: the closure makes only system calls that are async-signal-safe,
    // and its one buffer is on its own stack.
    unsafe {
        command.pre_exec(move || {
            close_on_exec_beyond_stdio(table);
            Ok(())
        });
    }
    command
}

/// A command for `program`. Elsewhere than macOS the standard library makes
/// each pipe close-on-exec as it makes it, so a child is born holding none.
#[cfg(not(target_os = "macos"))]
#[must_use]
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    Command::new(program)
}

/// Start `command`'s child in a session of its own, which it leads, so it has
/// no terminal and its process group is the one that ends it with what it
/// started.
///
/// A child left in Trunk's terminal session but outside its foreground group is
/// stopped as soon as it reads the terminal or takes it over, as `ssh` does to
/// ask for a passphrase and an interactive login shell does as it starts, and it
/// then waits, stopped, until whoever waits on it gives up. In a session of its
/// own it finds no terminal at all, as it does when Trunk is opened from the
/// Finder.
#[cfg(unix)]
pub fn lead_own_session(command: &mut Command) {
    // SAFETY: setsid is async-signal-safe and the closure allocates nothing.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

/// Mark close-on-exec every descriptor this process holds beyond the standard
/// three. It asks the kernel which ones it holds, and marks every number below
/// `table` instead only when they do not fit the room it asked with, since that
/// costs a call per number.
#[cfg(target_os = "macos")]
fn close_on_exec_beyond_stdio(table: libc::c_int) {
    const ROOM: usize = 1024;
    let mut held = [libc::proc_fdinfo {
        proc_fd: 0,
        proc_fdtype: 0,
    }; ROOM];
    let room = libc::c_int::try_from(std::mem::size_of_val(&held)).unwrap_or(libc::c_int::MAX);
    let listed = unsafe {
        libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDLISTFDS,
            0,
            held.as_mut_ptr().cast(),
            room,
        )
    };

    if listed > 0 && listed < room {
        let count = usize::try_from(listed).unwrap_or(0) / std::mem::size_of::<libc::proc_fdinfo>();
        for entry in &held[..count] {
            close_on_exec(entry.proc_fd);
        }
    } else {
        for fd in 0..table {
            close_on_exec(fd);
        }
    }
}

#[cfg(target_os = "macos")]
fn close_on_exec(fd: libc::c_int) {
    if fd > libc::STDERR_FILENO {
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
}

#[cfg(all(test, unix))]
mod tests {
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
}

#[cfg(all(test, target_os = "macos"))]
mod descriptor_tests {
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
}
