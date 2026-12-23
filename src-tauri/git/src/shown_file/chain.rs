//! The chain of versions below a shown one, each step a diff a view draws.

use std::path::Path;

use git2::{Delta, ErrorCode, FileMode, ObjectType, Oid, Repository};

use super::ShownFile;
use super::under_index::{commits_under_index, index_over};
use crate::blob_reader::{BoundedRead, read_working_tree_bytes_without_links};
use crate::diff::{DiffRequestOptions, commit_diff};
use crate::error::{Code, TrunkError};
use crate::head;
use crate::history_start::HistoryStart;
use crate::line_origin::{Refusal, StartVersion, UncommittedChange, UncommittedVersion, Version};
use crate::working_text::cleaned;

/// Why building a chain stopped: a refusal to report, or a failure to raise.
pub(super) enum Stop {
    Refused(Refusal),
    Failed(TrunkError),
}

impl From<Refusal> for Stop {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<TrunkError> for Stop {
    fn from(error: TrunkError) -> Self {
        Self::Failed(error)
    }
}

impl From<git2::Error> for Stop {
    fn from(error: git2::Error) -> Self {
        Self::Failed(error.into())
    }
}

/// The versions below a shown one, each read up to `limit` bytes.
pub(super) struct Chains<'r> {
    pub(super) repo: &'r Repository,
    pub(super) limit: u64,
}

impl Chains<'_> {
    pub(super) fn shown(&self, shown: ShownFile, path: &str) -> Result<Version, Stop> {
        match shown {
            ShownFile::Commit(commit) => self.start(commit, path)?.ok_or_else(|| absent(path)),
            ShownFile::Head => {
                let head = head::commit_id(self.repo)?.ok_or_else(|| absent(path))?;
                self.start(head.oid(), path)?.ok_or_else(|| absent(path))
            }
            ShownFile::Index => self.index(path),
            ShownFile::WorkingTree => self.working_tree(path),
            ShownFile::Stash(commit) => self.over_parent(commit, path, UncommittedChange::Stashed),
            ShownFile::Snapshot(commit) => {
                self.over_parent(commit, path, UncommittedChange::KeptByReview)
            }
        }
    }

    /// The history start at `commit` and `path`, or `None` where the commit has no
    /// file there.
    fn start(&self, commit: Oid, path: &str) -> Result<Option<Version>, Stop> {
        let tree = self.repo.find_commit(commit)?.tree()?;

        Ok(self.tree_text(&tree, path)?.map(|text| {
            Version::Start(StartVersion {
                start: HistoryStart::new(commit, path),
                text,
            })
        }))
    }

    fn tree_text(&self, tree: &git2::Tree<'_>, path: &str) -> Result<Option<Vec<u8>>, Stop> {
        let entry = match tree.get_path(Path::new(path)) {
            Ok(entry) => entry,
            Err(error) if error.code() == ErrorCode::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };

        refuse_special_mode(u32::try_from(entry.filemode()).unwrap_or_default())?;
        if entry.kind() != Some(ObjectType::Blob) {
            return Ok(None);
        }

        self.blob_text(entry.id()).map(Some)
    }

    fn blob_text(&self, id: Oid) -> Result<Vec<u8>, Stop> {
        let (size, _) = self.repo.odb()?.read_header(id)?;
        if size as u64 > self.limit {
            return Err(Refusal::TooLarge.into());
        }

        Ok(self.repo.find_blob(id)?.content().to_vec())
    }

    /// The index's stage-0 text at `path`, or `None` where the index has no entry.
    fn index_text(&self, index: &git2::Index, path: &str) -> Result<Option<Vec<u8>>, Stop> {
        if let Some(entry) = index.get_path(Path::new(path), 0) {
            refuse_special_mode(entry.mode)?;
            return self.blob_text(entry.id).map(Some);
        }

        if is_conflicted(index, path) {
            return Err(Refusal::Conflicted.into());
        }

        Ok(None)
    }

    /// The index over HEAD, then over each commit a merge in progress brings in, all
    /// diffed against the one index read here, as the staged view diffs HEAD.
    fn index(&self, path: &str) -> Result<Version, Stop> {
        let index = self.repo.index()?;
        let text = self.index_text(&index, path)?.ok_or_else(|| absent(path))?;

        let mut below = Vec::new();
        for commit in commits_under_index(self.repo)? {
            let diff = index_over(self.repo, &index, commit)?;
            below.extend(self.start_below(&diff, commit, path)?);
        }

        Ok(Version::Uncommitted(UncommittedVersion {
            text,
            change: UncommittedChange::Staged,
            below,
        }))
    }

    fn working_tree(&self, path: &str) -> Result<Version, Stop> {
        self.working_tree_read(path).map(|(_, version)| version)
    }

    /// The working tree's version at `path`, with the bytes it was read from.
    fn working_tree_read(&self, path: &str) -> Result<(Vec<u8>, Version), Stop> {
        let index = self.repo.index()?;
        let entry = index.get_path(Path::new(path), 0);
        if let Some(entry) = &entry {
            match refuse_special_mode(entry.mode) {
                Err(Stop::Refused(Refusal::Symlink)) if self.links_are_plain_files()? => {
                    return Err(Refusal::Symlink.into());
                }
                Err(Stop::Refused(Refusal::Symlink)) => {}
                refused => refused?,
            }
        }

        let bytes = match read_working_tree_bytes_without_links(self.repo, path, self.limit)? {
            BoundedRead::Bytes(bytes) => bytes,
            BoundedRead::OverLimit => return Err(Refusal::TooLarge.into()),
            BoundedRead::Link => return Err(Refusal::Symlink.into()),
        };
        let text = cleaned(self.repo, path, &bytes)?.map_err(Stop::Refused)?;

        let (change, below) = if entry.is_some() || is_conflicted(&index, path) {
            let below = match self.index(path) {
                Err(Stop::Refused(Refusal::Symlink)) => Vec::new(),
                below => vec![below?],
            };
            (UncommittedChange::Unstaged, below)
        } else {
            (UncommittedChange::Untracked, Vec::new())
        };
        let version = Version::Uncommitted(UncommittedVersion {
            text,
            change,
            below,
        });

        Ok((bytes, version))
    }

    /// A stash or a review snapshot, one change over its first parent.
    fn over_parent(
        &self,
        commit: Oid,
        path: &str,
        change: UncommittedChange,
    ) -> Result<Version, Stop> {
        let commit = self.repo.find_commit(commit)?;
        let text = self
            .tree_text(&commit.tree()?, path)?
            .ok_or_else(|| absent(path))?;

        let mut below = Vec::new();
        if commit.parent_count() > 0 {
            let diff = commit_diff(self.repo, &commit, &DiffRequestOptions::default())?;
            below.extend(self.start_below(&diff, commit.parent_id(0)?, path)?);
        }

        Ok(Version::Uncommitted(UncommittedVersion {
            text,
            change,
            below,
        }))
    }

    /// The start at `commit` for `path`, followed back through the rename `diff`
    /// pairs, or `None` where the step added the file.
    fn start_below(
        &self,
        diff: &git2::Diff<'_>,
        commit: Oid,
        path: &str,
    ) -> Result<Option<Version>, Stop> {
        path_below(diff, path)?.map_or(Ok(None), |below| self.start(commit, &below))
    }

    /// Whether `core.symlinks` is off, so a link is checked out as a plain file
    /// holding its target.
    fn links_are_plain_files(&self) -> Result<bool, Stop> {
        match self.repo.config()?.get_bool("core.symlinks") {
            Ok(symlinks) => Ok(!symlinks),
            Err(error) if error.code() == ErrorCode::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }
}

/// A submodule's or a link's entry mode, whose side has no lines.
fn refuse_special_mode(mode: u32) -> Result<(), Stop> {
    if mode == u32::from(FileMode::Commit) {
        return Err(Refusal::Submodule.into());
    }

    if mode == u32::from(FileMode::Link) {
        return Err(Refusal::Symlink.into());
    }

    Ok(())
}

/// Whether the index holds `path` only at the conflict stages 1 to 3.
fn is_conflicted(index: &git2::Index, path: &str) -> bool {
    (1..=3).any(|stage| index.get_path(Path::new(path), stage).is_some())
}

/// The path `path` had before `diff`'s step, or `None` where the step added it. A
/// path the step left alone has no delta and keeps its name.
fn path_below(diff: &git2::Diff<'_>, path: &str) -> Result<Option<String>, Stop> {
    let delta = diff
        .deltas()
        .filter(|delta| delta.status() != Delta::Deleted)
        .find(|delta| delta.new_file().path() == Some(Path::new(path)));
    match delta {
        None => Ok(Some(path.to_owned())),
        Some(delta) if matches!(delta.status(), Delta::Added | Delta::Untracked) => Ok(None),
        Some(delta) => delta
            .old_file()
            .path_bytes()
            .and_then(|old| std::str::from_utf8(old).ok())
            .map(|old| Some(old.to_owned()))
            .ok_or(Stop::Refused(Refusal::PathNotUtf8)),
    }
}

fn absent(path: &str) -> Stop {
    Stop::Failed(TrunkError::new(
        Code::NotFound,
        format!("no file at {path} on this side"),
    ))
}

#[cfg(test)]
mod tests;
