//! The version a view's side shows, with the chain of versions below it.
//!
//! The line origin walks the chain. Each step is a diff a view draws: the index over
//! HEAD and each `MERGE_HEAD`, the working tree over the index, a stash over its
//! base, a review snapshot over its parent.

use std::path::Path;

use git2::{AttrCheckFlags, AttrValue, Delta, ErrorCode, FileMode, ObjectType, Oid, Repository};

use crate::blob_reader::{BoundedRead, is_binary, read_working_tree_bytes_without_links};
use crate::diff::{DiffRequestOptions, commit_diff};
use crate::error::{Code, TrunkError};
use crate::line_origin::{
    HistoryStart, MAX_LINES, MAX_TEXT_BYTES, Refusal, UncommittedChange, UncommittedVersion,
    Version, line_count,
};
use crate::renames::{Sides, paired_diff};
use crate::working_text::cleaned;

/// What one side of a view displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownFile {
    Commit(Oid),
    Head,
    Index,
    WorkingTree,
    Stash(Oid),
    Snapshot(Oid),
}

/// The version `shown` displays at `path`, with every version below it, or why its
/// lines have no origin Trunk can name.
///
/// # Errors
///
/// When the side has no file at `path`, or libgit2 or the file system fails.
pub fn version_of(
    repo: &Repository,
    shown: ShownFile,
    path: &str,
) -> Result<Result<Version, Refusal>, TrunkError> {
    version_within(
        repo,
        shown,
        path,
        Limits {
            bytes: MAX_TEXT_BYTES,
            lines: MAX_LINES,
        },
    )
}

/// The commits `shown` sits on, each with the path `path` pairs with there.
///
/// They are HEAD and each `MERGE_HEAD` for the index and the working tree, a stash's
/// base, a snapshot's parent, or the commit itself. A path the step added is tried as
/// `path`. They are where a file with no lines to follow, or none a commit holds, can
/// still have a history, so paths travel as the bytes git holds.
///
/// # Errors
///
/// When libgit2 cannot read the commits, the index, or the diff between them.
pub fn commits_below(
    repo: &Repository,
    shown: ShownFile,
    path: &[u8],
) -> Result<Vec<(Oid, Vec<u8>)>, TrunkError> {
    let at = |diff: &git2::Diff<'_>, commit: Oid| {
        let paired = diff
            .deltas()
            .filter(|delta| delta.status() != Delta::Deleted)
            .find(|delta| delta.new_file().path_bytes() == Some(path))
            .filter(|delta| !matches!(delta.status(), Delta::Added | Delta::Untracked))
            .and_then(|delta| delta.old_file().path_bytes());
        (commit, paired.unwrap_or(path).to_vec())
    };
    match shown {
        ShownFile::Commit(commit) => Ok(vec![(commit, path.to_vec())]),
        ShownFile::Head => Ok(head_commit(repo)?
            .map(|head| (head, path.to_vec()))
            .into_iter()
            .collect()),
        ShownFile::Index | ShownFile::WorkingTree => {
            let index = repo.index()?;
            let mut below = Vec::new();
            for commit in commits_under_index(repo)? {
                let tree = repo.find_commit(commit)?.tree()?;
                let sides = Sides::Index {
                    head: Some(&tree),
                    index: &index,
                };
                let diff = paired_diff(repo, sides, &DiffRequestOptions::default())?;
                below.push(at(&diff, commit));
            }
            Ok(below)
        }
        ShownFile::Stash(commit) | ShownFile::Snapshot(commit) => {
            let commit = repo.find_commit(commit)?;
            if commit.parent_count() == 0 {
                return Ok(Vec::new());
            }
            let diff = commit_diff(repo, &commit, &DiffRequestOptions::default())?;
            Ok(vec![at(&diff, commit.parent_id(0)?)])
        }
    }
}

/// HEAD, with the path the file `commit` holds at `path` has there, or `None` where
/// HEAD is `commit` or names none.
///
/// A path HEAD no longer holds is followed to where the file was renamed, and kept
/// where it was deleted, since its history from HEAD still lists the deletion.
///
/// # Errors
///
/// When libgit2 cannot read HEAD, either tree, or the diff between them.
pub fn file_at_head(
    repo: &Repository,
    commit: Oid,
    path: &[u8],
) -> Result<Option<(Oid, Vec<u8>)>, TrunkError> {
    let Some(head) = head_commit(repo)?.filter(|head| *head != commit) else {
        return Ok(None);
    };
    let tree = repo.find_commit(head)?.tree()?;
    if tree.get_path(crate::staging::git_path(path)?).is_ok() {
        return Ok(Some((head, path.to_vec())));
    }

    let then = repo.find_commit(commit)?.tree()?;
    let sides = Sides::Trees {
        old: Some(&then),
        new: Some(&tree),
    };
    let diff = paired_diff(repo, sides, &DiffRequestOptions::default())?;
    let renamed = diff
        .deltas()
        .filter(|delta| delta.status() == Delta::Renamed)
        .find(|delta| delta.old_file().path_bytes() == Some(path))
        .and_then(|delta| delta.new_file().path_bytes());

    Ok(Some((head, renamed.unwrap_or(path).to_vec())))
}

/// The largest version the line origin reads, in bytes and in lines.
#[derive(Debug, Clone, Copy)]
struct Limits {
    bytes: u64,
    lines: u32,
}

fn version_within(
    repo: &Repository,
    shown: ShownFile,
    path: &str,
    limits: Limits,
) -> Result<Result<Version, Refusal>, TrunkError> {
    let chains = Chains {
        repo,
        limit: limits.bytes,
    };
    settled(
        chains
            .shown(shown, path)
            .and_then(|version| followable(repo, path, version, &limits)),
    )
}

/// `version`, or why the views draw no lines of it.
fn followable(
    repo: &Repository,
    path: &str,
    version: Version,
    limits: &Limits,
) -> Result<Version, Stop> {
    if is_binary_in_the_views(repo, path, &version)? {
        return Err(Stop::Refused(Refusal::Binary));
    }
    if any_version_has_more_lines(&version, limits.lines) {
        return Err(Stop::Refused(Refusal::TooLarge));
    }
    Ok(version)
}

fn settled<T>(built: Result<T, Stop>) -> Result<Result<T, Refusal>, TrunkError> {
    match built {
        Ok(built) => Ok(Ok(built)),
        Err(Stop::Refused(refusal)) => Ok(Err(refusal)),
        Err(Stop::Failed(error)) => Err(error),
    }
}

/// Why building a chain stopped: a refusal to report, or a failure to raise.
enum Stop {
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

struct Chains<'r> {
    repo: &'r Repository,
    limit: u64,
}

impl Chains<'_> {
    fn shown(&self, shown: ShownFile, path: &str) -> Result<Version, Stop> {
        match shown {
            ShownFile::Commit(commit) => self.start(commit, path)?.ok_or_else(|| absent(path)),
            ShownFile::Head => {
                let head = head_commit(self.repo)?.ok_or_else(|| absent(path))?;
                self.start(head, path)?.ok_or_else(|| absent(path))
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
            Version::Start(HistoryStart {
                commit,
                path: path.to_owned(),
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
            let tree = self.repo.find_commit(commit)?.tree()?;
            let sides = Sides::Index {
                head: Some(&tree),
                index: &index,
            };
            let diff = paired_diff(self.repo, sides, &DiffRequestOptions::default())?;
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

/// HEAD, then each commit a merge in progress brings in.
fn commits_under_index(repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
    let mut commits: Vec<Oid> = head_commit(repo)?.into_iter().collect();
    for theirs in merge_heads(repo)? {
        if !commits.contains(&theirs) {
            commits.push(theirs);
        }
    }
    Ok(commits)
}

fn head_commit(repo: &Repository) -> Result<Option<Oid>, TrunkError> {
    match repo.head() {
        Ok(head) => Ok(Some(head.peel_to_commit()?.id())),
        Err(error) if matches!(error.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => {
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

/// The commits a merge in progress brings in, one per line of `MERGE_HEAD`, which
/// libgit2 reads only through a mutable repository.
fn merge_heads(repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
    let listed = match std::fs::read_to_string(repo.path().join("MERGE_HEAD")) {
        Ok(listed) => listed,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(TrunkError::new(Code::IoError, error.to_string())),
    };
    listed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| Oid::from_str(line).map_err(TrunkError::from))
        .collect()
}

fn absent(path: &str) -> Stop {
    Stop::Failed(TrunkError::new(
        Code::NotFound,
        format!("no file at {path} on this side"),
    ))
}

/// Binary by the rule the diff views follow, decided once for every version in the
/// chain: a set `diff` attribute forces text, an unset one (`-diff`, `binary`) forces
/// binary, a named driver's `binary` setting decides, and otherwise libgit2's content
/// check on any version does.
fn is_binary_in_the_views(
    repo: &Repository,
    path: &str,
    version: &Version,
) -> Result<bool, TrunkError> {
    let attribute = repo.get_attr(Path::new(path), "diff", AttrCheckFlags::FILE_THEN_INDEX)?;
    Ok(match AttrValue::from_string(attribute) {
        AttrValue::False => true,
        AttrValue::True => false,
        AttrValue::String(driver) => {
            driver_binary(repo, driver)?.unwrap_or_else(|| any_version_has_a_nul(version))
        }
        AttrValue::Bytes(_) | AttrValue::Unspecified => any_version_has_a_nul(version),
    })
}

/// A named diff driver's `diff.<name>.binary`, which libgit2's driver lookup reads
/// before it falls back to checking content. Like libgit2's
/// `git_config__get_bool_force`, a value that is missing or not a boolean, `auto`
/// among them, leaves the content check to decide.
fn driver_binary(repo: &Repository, driver: &str) -> Result<Option<bool>, TrunkError> {
    Ok(repo
        .config()?
        .get_bool(&format!("diff.{driver}.binary"))
        .ok())
}

fn any_version_has_more_lines(version: &Version, lines: u32) -> bool {
    line_count(version.text()) > lines
        || matches!(version, Version::Uncommitted(uncommitted)
            if uncommitted.below.iter().any(|below| any_version_has_more_lines(below, lines)))
}

/// libgit2's content check on every version: a NUL in the first 8000 bytes, the
/// probe `git_diff_driver_content_is_binary` makes and [`is_binary`] ports.
fn any_version_has_a_nul(version: &Version) -> bool {
    is_binary(version.text())
        || matches!(version, Version::Uncommitted(uncommitted)
            if uncommitted.below.iter().any(any_version_has_a_nul))
}

#[cfg(test)]
mod tests;
