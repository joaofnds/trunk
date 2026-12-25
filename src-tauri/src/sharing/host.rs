use std::path::PathBuf;

use trunk_git::error::{Code, TrunkError};

use super::agent::{self, Job, Trunk};
use super::folders::Folders;

#[derive(Debug, Clone)]
pub(crate) enum Host {
    Mac(Box<Places>),
    OtherSystem,
}

#[derive(Debug, Clone)]
pub(crate) struct Places {
    pub plist: PathBuf,
    pub data: PathBuf,
    pub last_exit: PathBuf,
    pub refusals: PathBuf,
    pub secret: PathBuf,
    pub program: PathBuf,
    pub cannot_share: Option<String>,
}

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
    pub(super) fn job(&self) -> Job<'_> {
        Job {
            program: &self.program,
            data: &self.data,
        }
    }
}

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
