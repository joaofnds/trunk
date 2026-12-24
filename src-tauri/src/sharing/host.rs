use std::path::PathBuf;

use trunk_git::error::{Code, TrunkError};

use super::agent::{self, Job, Trunk};
use super::folders::Folders;

/// The system Trunk runs on, as far as sharing goes.
#[derive(Debug, Clone)]
pub(crate) enum Host {
    /// A Mac, with sharing's files at these places.
    Mac(Box<Places>),
    /// A system other than macOS, where sharing is not built.
    OtherSystem,
}

/// Where sharing keeps its files, and the Trunk that would share.
#[derive(Debug, Clone)]
pub(crate) struct Places {
    pub plist: PathBuf,
    /// The folder the listener keeps its files and store in.
    pub data: PathBuf,
    pub last_exit: PathBuf,
    /// The log of why the listener refused each connection.
    pub refusals: PathBuf,
    /// The secret the listener admits requests by.
    pub secret: PathBuf,
    /// This Trunk's program, which the plist names when it turns sharing on.
    pub program: PathBuf,
    /// Why this Trunk cannot share, if it cannot: it is another build than the
    /// released one, or it is not installed in Applications.
    pub cannot_share: Option<String>,
}

/// What the Trunk built under `identifier` shares from.
///
/// A Mac (`macos`) keeps sharing's files in its `folders`, beside this Trunk's
/// `program`. Another system, where sharing is not built, asks for neither.
pub(crate) fn host(
    identifier: &str,
    macos: bool,
    folders: impl FnOnce() -> Result<Folders, TrunkError>,
    program: impl FnOnce() -> std::io::Result<PathBuf>,
) -> Result<Host, TrunkError> {
    if !macos {
        return Ok(Host::OtherSystem);
    }
    let program = program().map_err(|error| {
        TrunkError::new(
            Code::NoProgram,
            format!("Trunk cannot tell where it runs from: {error}"),
        )
    })?;
    let folders = folders()?;

    Ok(Host::Mac(Box::new(places(identifier, program, &folders))))
}

impl Places {
    /// The job the launch agent runs once this Trunk turns sharing on.
    pub(super) fn job(&self) -> Job<'_> {
        Job {
            program: &self.program,
            data: &self.data,
        }
    }
}

/// Where the Trunk built under `identifier`, running as `program`, keeps sharing's
/// files in `folders`, and whether it may share.
#[must_use]
pub(crate) fn places(identifier: &str, program: PathBuf, folders: &Folders) -> Places {
    Places {
        plist: agent::plist_path(&folders.home),
        data: folders.data.clone(),
        last_exit: crate::serve::last_exit::within(&folders.data),
        refusals: crate::serve::refusals::within(&folders.data),
        secret: crate::serve::secret::within(&folders.data),
        cannot_share: Trunk {
            program: &program,
            identifier,
        }
        .refusal_to_share(&folders.home),
        program,
    }
}

#[cfg(test)]
mod tests;
