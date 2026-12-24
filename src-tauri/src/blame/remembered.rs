use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use git2::{Commit, Repository};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::history_start::HistoryStart;

use super::settings::BlameSettings;
use super::{Blame, BlameQuery, Detection, IgnoreLists, blame};

/// Blames git already answered.
///
/// A commit's text and history never change, so a file blamed once at the commit that
/// last changed it answers every commit that shows it unchanged, until something in
/// [`BlameSettings`] differs.
pub(crate) struct RememberedBlames {
    /// How many runs are kept over all versions, which bounds the memory they take
    /// whatever the size of the files.
    room: usize,
    kept: Mutex<Kept>,
}

/// About 20 MB, enough for the forty most rewritten files of Trunk's own repository
/// or hundreds of ordinary ones.
const ROOM: usize = 50_000;

impl Default for RememberedBlames {
    fn default() -> Self {
        Self::new(ROOM)
    }
}

impl RememberedBlames {
    #[must_use]
    pub(crate) fn new(room: usize) -> Self {
        Self {
            room,
            kept: Mutex::default(),
        }
    }

    /// Who last changed the lines of `query`, asking git only for the lines no blame
    /// of the same version read.
    ///
    /// # Errors
    ///
    /// Returns what [`blame`] returns, and the git error when the repository at `dir`
    /// will not open or its configuration cannot be read.
    ///
    /// # Panics
    ///
    /// When a panic left the lock on the kept blames poisoned.
    pub(crate) async fn blame(&self, dir: &Path, query: &BlameQuery) -> Result<Blame, TrunkError> {
        let version = Version::read(dir, query).await?;
        let mut held = self.kept.lock().unwrap().recall(&version);

        let unread = held.unread(&query.lines);
        if !unread.is_empty() {
            let read = BlameQuery {
                start: version.start.clone(),
                lines: unread,
                ignore_lists: query.ignore_lists,
                detection: query.detection,
            };
            held.join(blame(dir, &read).await?);
            let mut kept = self.kept.lock().unwrap();
            kept.keep(version, held.clone(), self.room);
        }

        Ok(held.of(&query.lines))
    }
}

/// One text of a file with one history below it, blamed one way.
#[derive(PartialEq, Eq)]
struct Version {
    dir: PathBuf,
    /// At the commit that last changed the file, or the nearest one looked at.
    start: HistoryStart,
    ignore_lists: IgnoreLists,
    detection: Detection,
    settings: BlameSettings,
}

impl Version {
    async fn read(dir: &Path, query: &BlameQuery) -> Result<Self, TrunkError> {
        let (dir, start) = (dir.to_path_buf(), query.start.clone());
        let (ignore_lists, detection) = (query.ignore_lists, query.detection);

        tauri::async_runtime::spawn_blocking(move || {
            let settings = BlameSettings::read(&dir)?;
            let commit = last_change(&Repository::open(&dir)?, &start)?;
            Ok(Self {
                dir,
                start: HistoryStart { commit, ..start },
                ignore_lists,
                detection,
                settings,
            })
        })
        .await
        .map_err(|e| TrunkError::new(Code::SpawnError, e.to_string()))?
    }
}

/// How many commits are looked at for the one that last changed a file, so a file
/// untouched for years costs no more than a blame of it.
const COMMITS_LOOKED_AT: usize = 256;

/// The commit that last changed the file as `start` shows it, or `start`'s own where
/// none of the commits looked at did.
///
/// It follows git, which passes a file whole to the first parent that holds the same
/// text, so blaming the file at either commit credits the same lines.
fn last_change(repo: &Repository, start: &HistoryStart) -> Result<CommitId, TrunkError> {
    let path = trunk_git::git_path::git_path(&start.path)?;
    let text = |commit: &Commit<'_>| Some(commit.tree().ok()?.get_path(path).ok()?.id());

    let mut commit = repo.find_commit(start.commit.oid())?;
    let shown = text(&commit);
    if shown.is_none() {
        return Ok(start.commit);
    }

    for _ in 0..COMMITS_LOOKED_AT {
        let Some(same) = commit.parents().find(|parent| text(parent) == shown) else {
            return Ok(commit.id().into());
        };
        commit = same;
    }

    Ok(start.commit)
}

/// Each version's blame, the one asked for longest ago first.
#[derive(Default)]
struct Kept(Vec<(Version, Blame)>);

impl Kept {
    fn recall(&mut self, version: &Version) -> Blame {
        let Some(at) = self.0.iter().position(|(kept, _)| kept == version) else {
            return Blame::default();
        };

        let recalled = self.0.remove(at);
        let blame = recalled.1.clone();
        self.0.push(recalled);
        blame
    }

    fn keep(&mut self, version: Version, blame: Blame, room: usize) {
        self.0.retain(|(kept, _)| *kept != version);
        self.0.push((version, blame));

        while self.0.len() > 1 && self.runs() > room {
            self.0.remove(0);
        }
    }

    fn runs(&self) -> usize {
        self.0.iter().map(|(_, blame)| blame.runs.len()).sum()
    }
}

impl Blame {
    /// The lines of `asked` no run credits.
    fn unread(&self, asked: &[RangeInclusive<u32>]) -> Vec<RangeInclusive<u32>> {
        let mut unread = Vec::new();
        for lines in asked {
            let mut next = *lines.start();
            for run in &self.runs {
                if run.line > *lines.end() {
                    break;
                }
                if run.line > next {
                    unread.push(next..=run.line - 1);
                }
                next = next.max(run.line + run.count);
            }
            if next <= *lines.end() {
                unread.push(next..=*lines.end());
            }
        }
        unread
    }

    /// Adds `other`, a blame of lines this one credits none of.
    fn join(&mut self, other: Self) {
        self.runs.extend(other.runs);
        self.runs.sort_by_key(|run| run.line);
        self.commits.extend(other.commits);
    }

    /// The part of the blame that credits `asked`.
    fn of(&self, asked: &[RangeInclusive<u32>]) -> Self {
        let runs: Vec<_> = asked
            .iter()
            .flat_map(|lines| self.runs.iter().filter_map(|run| run.within(lines)))
            .collect();
        let commits = runs
            .iter()
            .filter_map(|run| Some((run.commit, self.commits.get(&run.commit)?.clone())))
            .collect();

        Self { runs, commits }
    }
}

#[cfg(test)]
mod tests;
