//! A folder on this machine, listed for a window on another machine that looks for a
//! repository this Trunk never opened.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use trunk_git::error::{Code, TrunkError};

/// A folder on this machine, as a window on another machine browses it.
#[derive(Debug, Serialize)]
pub(crate) struct Folder {
    /// Its full path here.
    path: String,
    /// Whether it is a repository itself.
    repository: bool,
    /// Its subfolders, in no order.
    entries: Vec<Entry>,
}

impl Folder {
    /// The folder `asked`, home when none is asked, with its subfolders. `asked` is a
    /// full path, or one that starts with `~`, read from `home`. The folder is answered
    /// by the one path the file system gives it, however it was spelled, so the folders
    /// macOS asks about are known by that path too.
    pub(crate) fn at(asked: Option<&str>, home: &Path) -> Result<Self, TrunkError> {
        let spelled = match asked {
            None | Some("~") => home.to_path_buf(),
            Some(asked) => match asked.strip_prefix("~/") {
                Some(in_home) => home.join(in_home),
                None if asked.starts_with('/') => Path::new(asked).to_path_buf(),
                None => {
                    return Err(TrunkError::new(
                        Code::RelativeFolder,
                        format!("{asked} is not a folder's full path"),
                    ));
                }
            },
        };
        let unread = |failed: std::io::Error| unreadable(&spelled.to_string_lossy(), &failed);
        let folder = spelled.canonicalize().map_err(unread)?;
        let read = std::fs::read_dir(&folder).map_err(unread)?;

        let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
        let asked_about: Vec<_> = ASKED_ABOUT.iter().map(|name| home.join(name)).collect();
        let found: Vec<_> = read.collect::<Result<_, _>>().map_err(unread)?;
        let entries = found
            .iter()
            .filter_map(|found| entry(found, &folder, &asked_about))
            .collect();

        Ok(Self {
            repository: holds_git(&folder),
            path: folder.to_string_lossy().into_owned(),
            entries,
        })
    }
}

/// A subfolder of a folder being browsed.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Entry {
    name: String,
    /// Whether it holds a `.git` folder, or the `.git` file of a linked worktree.
    repository: bool,
    /// Whether Finder hides it.
    hidden: bool,
    /// When it last changed, in seconds since the Unix epoch.
    modified: u64,
}

/// The folders in home that macOS asks the user about before an app reads them. A
/// window on another machine lists them, but none is read until the user goes into
/// it, so listing home raises no prompt on a screen nobody watches.
const ASKED_ABOUT: [&str; 4] = [
    "Desktop",
    "Documents",
    "Downloads",
    "Library/Mobile Documents",
];

/// `found` in `folder` as an entry of the folder being browsed, `None` when it is no
/// folder. A link is never looked into. One that leads into a folder macOS asks
/// about is listed as it stands, with its own times, and not followed until the
/// user goes into it.
fn entry(found: &std::fs::DirEntry, folder: &Path, asked_about: &[PathBuf]) -> Option<Entry> {
    let path = found.path();
    let linked = found.file_type().ok()?.is_symlink();
    let metadata = if linked && leads_into(&path, folder, asked_about) {
        std::fs::symlink_metadata(&path).ok()?
    } else {
        let metadata = std::fs::metadata(&path).ok()?;
        if !metadata.is_dir() {
            return None;
        }
        metadata
    };
    let name = found.file_name().to_string_lossy().into_owned();

    Some(Entry {
        repository: !linked && !asked_about.contains(&path) && holds_git(&path),
        hidden: name.starts_with('.') || flagged_hidden(&metadata),
        modified: metadata
            .modified()
            .ok()
            .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs()),
        name,
    })
}

/// Whether the link at `link`, in `folder`, leads into one of `asked_about`, told
/// from what the link says alone, since following it would look inside. Letter case
/// is ignored, as the Mac's file system ignores it.
fn leads_into(link: &Path, folder: &Path, asked_about: &[PathBuf]) -> bool {
    let Ok(target) = std::fs::read_link(link) else {
        return false;
    };
    let mut led: Vec<String> = Vec::new();
    for part in folder.join(target).components() {
        match part {
            Component::RootDir | Component::Prefix(_) => led.clear(),
            Component::CurDir => {}
            Component::ParentDir => {
                led.pop();
            }
            Component::Normal(name) => led.push(name.to_string_lossy().to_lowercase()),
        }
    }

    asked_about.iter().any(|asked| {
        let asked: Vec<String> = asked
            .components()
            .filter_map(|part| match part {
                Component::Normal(name) => Some(name.to_string_lossy().to_lowercase()),
                _ => None,
            })
            .collect();
        led.starts_with(&asked)
    })
}

fn holds_git(folder: &Path) -> bool {
    std::fs::symlink_metadata(folder.join(".git")).is_ok()
}

#[cfg(target_os = "macos")]
fn flagged_hidden(metadata: &std::fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;

    metadata.st_flags() & libc::UF_HIDDEN != 0
}

#[cfg(not(target_os = "macos"))]
const fn flagged_hidden(_metadata: &std::fs::Metadata) -> bool {
    false
}

/// What a window is told when the folder `shown` could not be read.
fn unreadable(shown: &str, failed: &std::io::Error) -> TrunkError {
    let why = match failed.kind() {
        std::io::ErrorKind::NotFound => format!("{shown} does not exist"),
        std::io::ErrorKind::NotADirectory => format!("{shown} is not a folder"),
        std::io::ErrorKind::PermissionDenied => {
            format!("{shown} can't be read by Trunk there. macOS may ask on that Mac first")
        }
        _ => format!("{shown} can't be read: {failed}"),
    };

    TrunkError::new(Code::UnreadableFolder, why)
}

#[cfg(test)]
mod tests;
