//! The process a remote operation runs in, and how it is stopped.

#[derive(Clone, Copy, Debug)]
pub struct RemoteProcess {
    pub pid: u32,
    termination: Termination,
}

#[derive(Clone, Copy, Debug)]
enum Termination {
    Graceful,
    Forced,
}

impl RemoteProcess {
    #[must_use]
    pub const fn foreground(pid: u32) -> Self {
        Self {
            pid,
            termination: Termination::Graceful,
        }
    }

    #[must_use]
    pub const fn background(pid: u32) -> Self {
        Self {
            pid,
            termination: Termination::Forced,
        }
    }

    /// Stop the operation and its credential/transport children.
    pub fn stop(self) {
        #[cfg(unix)]
        if let Ok(pid) = i32::try_from(self.pid)
            && pid > 0
        {
            // SAFETY: this group is the session our child leads, so it holds only what the child started.
            unsafe {
                libc::kill(
                    -pid,
                    match self.termination {
                        Termination::Graceful => libc::SIGTERM,
                        Termination::Forced => libc::SIGKILL,
                    },
                );
            }
        }
        #[cfg(windows)]
        {
            let _ = trunk_git::child::command("taskkill")
                .args(["/PID", &self.pid.to_string(), "/T", "/F"])
                .output();
        }
    }

    #[cfg(unix)]
    pub(super) fn stop_and_wait(self) {
        Self::background(self.pid).stop();
        let Some(pid) = i32::try_from(self.pid).ok().filter(|&pid| pid > 0) else {
            return;
        };

        // SAFETY: we own the child; a null status pointer is permitted. ECHILD
        // means tokio already reaped it. No reservation is released before exit.
        while unsafe { libc::waitpid(pid, std::ptr::null_mut(), 0) } < 0
            && std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR)
        {}
    }

    #[cfg(windows)]
    pub(super) fn stop_and_wait(self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };

        // Hold a handle before termination so exit, rather than taskkill returning,
        // determines when an aborted executor's reservation can be released.
        // SAFETY: OpenProcess takes a process id and touches no memory of ours.
        let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, self.pid) };
        Self::background(self.pid).stop();
        if !process.is_null() {
            // SAFETY: OpenProcess returned this owned handle with wait access.
            unsafe {
                WaitForSingleObject(process, INFINITE);
                CloseHandle(process);
            }
        }
    }
}
