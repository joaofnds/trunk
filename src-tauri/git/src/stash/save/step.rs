use std::io;
use std::path::{Path, PathBuf};

#[cfg(unix)]
const SYMLINK_MODE: u32 = 0o120_000;
#[cfg(unix)]
const FILE_TYPE_BITS: u32 = 0o170_000;

/// One change to the working tree that takes a staged change out of it.
pub(super) enum Step {
    Write {
        path: PathBuf,
        content: Vec<u8>,
        mode: u32,
    },
    Delete {
        path: PathBuf,
    },
}

impl Step {
    pub(super) fn carry_out(self, workdir: &Path) -> io::Result<()> {
        match self {
            Self::Write {
                path,
                content,
                mode,
            } => {
                let target = workdir.join(path);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                // Removing first is what keeps the write below from following a symlink
                // still sitting here, into a file the plan never named.
                remove_file_or_link(&target)?;
                write_with_mode(&target, &content, mode)
            }
            Self::Delete { path } => {
                let target = workdir.join(path);
                remove_file_or_link(&target)?;
                remove_emptied_folders(&target, workdir);
                Ok(())
            }
        }
    }
}

fn remove_file_or_link(target: &Path) -> io::Result<()> {
    if target.is_symlink() || target.is_file() {
        std::fs::remove_file(target)?;
    }
    Ok(())
}

#[cfg(unix)]
fn write_with_mode(target: &Path, content: &[u8], mode: u32) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;

    if mode & FILE_TYPE_BITS == SYMLINK_MODE {
        return std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(content), target);
    }

    std::fs::write(target, content)?;
    std::fs::set_permissions(target, std::fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn write_with_mode(target: &Path, content: &[u8], _mode: u32) -> io::Result<()> {
    std::fs::write(target, content)
}

fn remove_emptied_folders(target: &Path, workdir: &Path) {
    let folders = target
        .ancestors()
        .skip(1)
        .take_while(|folder| *folder != workdir);
    for folder in folders {
        if std::fs::remove_dir(folder).is_err() {
            return;
        }
    }
}
