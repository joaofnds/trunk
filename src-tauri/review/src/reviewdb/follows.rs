mod thread;
mod timeline;

pub(crate) use thread::{AnchoredThread, Landed, LineRange, Lines, Move};
pub use timeline::{Followed, list_for_threads};

use super::commits::Rewrite;
use super::minted::Snapshots;
use super::{commits, history};
use rusqlite::Connection;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

pub(crate) struct References {
    pub(crate) threads: Vec<AnchoredThread>,
    pub(crate) oids: Vec<CommitId>,
    pub(crate) snapshots: Snapshots,
}

impl References {
    pub(crate) fn read(conn: &Connection, repo_path: &Path) -> Result<Self, TrunkError> {
        Ok(Self {
            threads: thread::on_commits(conn, repo_path)?,
            oids: members_and_fixes(conn, repo_path)?,
            snapshots: Snapshots::read(conn, repo_path)?,
        })
    }
}

fn members_and_fixes(conn: &Connection, repo_path: &Path) -> Result<Vec<CommitId>, TrunkError> {
    let mut oids = commits::in_repo(conn, repo_path)?;
    oids.extend(history::fix_commits_in_repo(conn, repo_path)?);

    Ok(oids)
}

pub(crate) fn apply(
    conn: &Connection,
    repo_path: &Path,
    moves: &[Move],
    rewrites: &[Rewrite],
    now: i64,
) -> Result<usize, TrunkError> {
    let threads = thread::apply(conn, moves, now)?;
    let others = rewrite_references(conn, repo_path, rewrites)?;

    Ok(threads + others)
}

fn rewrite_references(
    conn: &Connection,
    repo_path: &Path,
    rewrites: &[Rewrite],
) -> Result<usize, TrunkError> {
    let mut changed = 0;
    for rewrite in rewrites {
        changed += commits::replace_in_repo(conn, repo_path, rewrite)?;
        changed += history::replace_fix_commit(conn, repo_path, rewrite)?;
    }

    Ok(changed)
}
