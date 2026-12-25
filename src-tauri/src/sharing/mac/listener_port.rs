//! The loopback port the listener answers on, and who holds it.

use std::future::Future;
use std::path::PathBuf;
use std::process::Output;

use trunk_git::error::TrunkError;

use super::program::{answered, said, unanswered};
use crate::sharing::agent::LISTENER_PORT;
use crate::sharing::system::Listener;

const LSOF: &str = "/usr/sbin/lsof";

pub(super) struct ListenerPort {
    pub(super) number: u16,
    pub(super) lsof: PathBuf,
}

impl ListenerPort {
    pub(super) fn trunks() -> Self {
        Self {
            number: LISTENER_PORT,
            lsof: LSOF.into(),
        }
    }

    pub(super) async fn listener(
        &self,
        expired: impl Future<Output = ()>,
    ) -> Result<Listener, TrunkError> {
        let address = format!("-iTCP@127.0.0.1:{}", self.number);
        // lsof reads the socket table through the process's own table, which macOS
        // shows an app with no team identifier, where netstat lists no socket at all.
        let arguments = ["-nP", "-w", &address, "-sTCP:LISTEN", "-Fp"];
        let printed = answered(&self.lsof, &arguments, expired).await?;

        let Some(pid) = listener_from(&printed)? else {
            return Ok(Listener::Nobody);
        };

        Ok(executable(pid).map_or_else(
            || Listener::Unseen(format!("process {pid}")),
            Listener::Program,
        ))
    }

    pub(super) async fn answers(&self, expired: impl Future<Output = ()>) -> bool {
        tokio::select! {
            biased;
            () = expired => false,
            knocked = tokio::net::TcpStream::connect(("127.0.0.1", self.number)) => knocked.is_ok(),
        }
    }
}

/// Who listens on a port, from what `lsof` exited with and printed about it, or why
/// that cannot be told. lsof exits 1 and says nothing when nothing listens, as long as
/// `-w` keeps it from warning of a disk it could not look at.
fn listener_from(printed: &Output) -> Result<Option<u32>, TrunkError> {
    match printed.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&printed.stdout)
            .lines()
            .find_map(|line| line.strip_prefix('p')?.parse::<u32>().ok())),
        Some(1) if printed.stderr.is_empty() => Ok(None),
        _ => Err(unanswered(format!(
            "lsof could not list the listener's port: {}",
            said(printed)
        ))),
    }
}

/// The program process `pid` runs, read from the kernel's process table, which
/// every account can read for its own processes.
#[cfg(target_os = "macos")]
fn executable(pid: u32) -> Option<PathBuf> {
    let mut path = vec![0_u8; libc::PROC_PIDPATHINFO_MAXSIZE.unsigned_abs() as usize];
    // SAFETY: proc_pidpath writes at most `path.len()` bytes into `path`, which
    // lives until it returns, and reports how many it wrote.
    let written = unsafe {
        libc::proc_pidpath(
            i32::try_from(pid).ok()?,
            path.as_mut_ptr().cast(),
            u32::try_from(path.len()).ok()?,
        )
    };
    path.truncate(
        usize::try_from(written)
            .ok()
            .filter(|written| *written > 0)?,
    );

    Some(PathBuf::from(String::from_utf8(path).ok()?))
}

#[cfg(not(target_os = "macos"))]
fn executable(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
}

#[cfg(test)]
mod tests;
