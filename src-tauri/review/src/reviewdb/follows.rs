mod thread;
mod timeline;

pub(crate) use thread::{AnchoredThread, Landed, Lines, Move, re_anchor};
pub use timeline::{Followed, list_for_threads};

use std::path::Path;

use rusqlite::Connection;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::commits::Rewrite;
use super::minted::Snapshots;
use super::{commits, history};

pub(crate) struct References {
    pub(crate) threads: Vec<AnchoredThread>,
    pub(crate) oids: Vec<CommitId>,
    pub(crate) snapshots: Snapshots,
}

impl References {
    pub(crate) fn read(connection: &Connection, repo_path: &Path) -> Result<Self, TrunkError> {
        Ok(Self {
            threads: thread::on_commits(connection, repo_path)?,
            oids: members_and_fixes(connection, repo_path)?,
            snapshots: Snapshots::read(connection, repo_path)?,
        })
    }
}

fn members_and_fixes(
    connection: &Connection,
    repo_path: &Path,
) -> Result<Vec<CommitId>, TrunkError> {
    let mut oids = commits::in_repo(connection, repo_path)?;
    oids.extend(history::fix_commits_in_repo(connection, repo_path)?);

    Ok(oids)
}

pub(crate) fn apply(
    connection: &Connection,
    repo_path: &Path,
    moves: &[Move],
    rewrites: &[Rewrite],
    now: i64,
) -> Result<usize, TrunkError> {
    let threads = thread::apply(connection, moves, now)?;
    let others = rewrite_references(connection, repo_path, rewrites)?;

    Ok(threads + others)
}

fn rewrite_references(
    connection: &Connection,
    repo_path: &Path,
    rewrites: &[Rewrite],
) -> Result<usize, TrunkError> {
    let mut changed = 0;
    for rewrite in rewrites {
        changed += commits::replace_in_repo(connection, repo_path, rewrite)?;
        changed += history::replace_fix_commit(connection, repo_path, rewrite)?;
    }

    Ok(changed)
}
