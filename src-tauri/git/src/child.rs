mod process_group;

#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::process::{Command, Output};

pub use process_group::ProcessGroup;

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

/// A command for `program` that opens no console window, which Windows gives a console
/// program such as git when the one that starts it has no console, as an app has none.
#[cfg(windows)]
#[must_use]
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// A command for `program`. Elsewhere than macOS the standard library makes
/// each pipe close-on-exec as it makes it, so a child is born holding none.
#[cfg(all(unix, not(target_os = "macos")))]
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

/// Why a program that printed `output` failed: its standard error, or how it exited where
/// it left that empty.
#[must_use]
pub fn said(output: &Output) -> String {
    let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if said.is_empty() {
        return output.status.to_string();
    }

    said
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
mod tests;

#[cfg(all(test, target_os = "macos"))]
mod descriptor_tests;
