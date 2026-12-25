/// A process that leads a group of its own, which holds everything it started.
#[derive(Clone, Copy, Debug)]
pub struct RemoteProcess {
    pub pid: u32,
}

impl RemoteProcess {
    /// Asks the process to end, which git answers by removing the lock files it holds.
    #[cfg(unix)]
    pub fn stop(self) {
        self.signal(libc::SIGTERM);
    }

    #[cfg(windows)]
    pub fn stop(self) {
        self.kill();
    }

    /// Ends a process that would not stop. Git leaves its lock files behind, and then
    /// refuses to write what they lock.
    #[cfg(unix)]
    pub(crate) fn kill(self) {
        self.signal(libc::SIGKILL);
    }

    #[cfg(windows)]
    pub(crate) fn kill(self) {
        let _ = trunk_git::child::command("taskkill")
            .args(["/PID", &self.pid.to_string(), "/T", "/F"])
            .output();
    }

    #[cfg(unix)]
    fn signal(self, signal: libc::c_int) {
        if let Ok(pid) = i32::try_from(self.pid)
            && pid > 0
        {
            // SAFETY: this group is the session our child leads, so it holds only what the child started.
            unsafe {
                libc::kill(-pid, signal);
            }
        }
    }

    #[cfg(unix)]
    pub(super) fn kill_and_wait(self) {
        self.kill();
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
    pub(super) fn kill_and_wait(self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };

        // Hold a handle before termination so exit, rather than taskkill returning,
        // determines when an aborted executor's reservation can be released.
        // SAFETY: OpenProcess takes a process id and touches no memory of ours.
        let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, self.pid) };
        self.kill();
        if !process.is_null() {
            // SAFETY: OpenProcess returned this owned handle with wait access.
            unsafe {
                WaitForSingleObject(process, INFINITE);
                CloseHandle(process);
            }
        }
    }
}
