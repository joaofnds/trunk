//! Selection core: pure, testable range/selection helpers.
//!
//! These take a `&git2::Repository` (no Tauri state) so the range/validation
//! logic is provable against an in-process test repo; `commands/review.rs`
//! wraps them.

use serde::Serialize;
use trunk_git::error::{Code, TrunkError};
use trunk_git::types::RefLabel;
use ts_rs::TS;

/// A single commit in the review session, rendered by the panel and consumed as
/// a membership set by the graph.
///
/// Serialize-default `snake_case` matches `GraphCommit`, whose fields it copies 1:1.
#[derive(Debug, Serialize, Clone, TS)]
pub struct SessionCommit {
    pub oid: String,
    pub short_oid: String,
    pub summary: String,
    /// True when this commit is an auto-created review snapshot (working-tree or
    /// index), not a commit the user hand-picked. The panel hides EMPTY snapshot
    /// sections while keeping empty hand-picked sections (their
    /// per-commit "Add note" affordance). Set by `list_session_commits`.
    #[serde(default)]
    pub is_snapshot: bool,
    /// The ref naming the line of history the graph drew this commit on, so the
    /// panel can gather a review's commits by branch. None off the graph.
    pub lane_ref: Option<RefLabel>,
    /// The graph's lane colour for this commit. None off the graph.
    pub color_index: Option<usize>,
    pub author_timestamp: Option<i64>,
    /// False when the repository no longer has the commit at all.
    pub exists: bool,
    /// True when someone added the commit to the review; false for a commit
    /// that is in it only because a thread was left on it.
    pub picked: bool,
}

/// Validate that `[base..tip]` is a meaningful inclusive range.
///
/// Order matters: `graph_descendant_of(x, x)` is `false`, so the `base == tip`
/// case (valid under inclusive semantics → set `{base}`) MUST short-circuit
/// before the descendant check.
///
/// # Errors
///
/// `unrelated_history` when the two commits share no history, `bad_range` when
/// `base` is not an ancestor of `tip`, and a `git_*` code when libgit2 cannot
/// walk the graph between them.
pub fn validate_range(
    repo: &git2::Repository,
    base: git2::Oid,
    tip: git2::Oid,
) -> Result<(), TrunkError> {
    if base == tip {
        return Ok(());
    }
    repo.merge_base(base, tip)
        .map_err(|_| TrunkError::new(Code::UnrelatedHistory, "These commits share no history"))?;
    if !repo
        .graph_descendant_of(tip, base)
        .map_err(TrunkError::from)?
    {
        return Err(TrunkError::new(
            Code::BadRange,
            "Base is not an ancestor of tip",
        ));
    }
    Ok(())
}

/// Compute the OIDs in the inclusive range `[base..tip]`.
///
/// Walks `push(tip)` then hides EVERY parent of `base` so `base` itself stays in
/// the set while none of its ancestors do. Hiding all parents (not just the
/// first) matters when `base` is a merge commit: hiding only `parent(0)` would
/// leave the second-parent side branch reachable from `tip` and leak it into the
/// selection. A root-commit base (`parent_count() == 0`) hides nothing,
/// mirroring the verified `interactive_rebase.rs` fallback, so it never panics.
///
/// # Errors
///
/// A `git_*` code when `base` is not a commit in `repo` or the revwalk fails.
pub fn compute_range_oids(
    repo: &git2::Repository,
    base: git2::Oid,
    tip: git2::Oid,
) -> Result<Vec<String>, TrunkError> {
    let mut revwalk = repo.revwalk().map_err(TrunkError::from)?;
    revwalk
        .set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)
        .map_err(TrunkError::from)?;
    revwalk.push(tip).map_err(TrunkError::from)?;

    let base_commit = repo.find_commit(base).map_err(TrunkError::from)?;
    for i in 0..base_commit.parent_count() {
        revwalk
            .hide(base_commit.parent_id(i).map_err(TrunkError::from)?)
            .map_err(TrunkError::from)?;
    }
    // Root commit base: hide nothing — the whole ancestry through tip is included.

    revwalk
        .map(|oid| oid.map(|o| o.to_string()).map_err(TrunkError::from))
        .collect()
}

/// Order the session set by the full cached graph order, deduped, as the session's
/// commit list.
///
/// OIDs present in the cached `graph` come first in graph order; any
/// selected OID absent from the graph is appended via `repo.find_commit`, and an
/// OID that even `find_commit` can't resolve is included with an `(unavailable)`
/// summary rather than silently dropped.
#[must_use]
pub fn intersect_graph_order(
    commits: &[String],
    graph: &trunk_git::types::GraphResult,
    repo: &git2::Repository,
) -> Vec<SessionCommit> {
    let want: std::collections::HashSet<&String> = commits.iter().collect();
    let mut out: Vec<SessionCommit> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    for c in graph.commits.iter().filter(|c| want.contains(&c.oid)) {
        if seen.insert(c.oid.clone()) {
            out.push(SessionCommit {
                oid: c.oid.clone(),
                short_oid: c.short_oid.clone(),
                summary: c.summary.clone(),
                is_snapshot: false,
                lane_ref: c.lane_ref.clone(),
                color_index: Some(c.color_index),
                author_timestamp: Some(c.author_timestamp),
                exists: true,
                picked: true,
            });
        }
    }

    // Fallback: selected OIDs not in the cached graph (orphaned/force-pushed).
    for oid_str in commits {
        if !seen.insert(oid_str.clone()) {
            continue;
        }
        let found = git2::Oid::from_str(oid_str)
            .ok()
            .and_then(|oid| repo.find_commit(oid).ok());
        let summary = found
            .as_ref()
            .and_then(|c| {
                c.summary()
                    .ok()
                    .flatten()
                    .map(std::borrow::ToOwned::to_owned)
            })
            .unwrap_or_else(|| "(unavailable)".to_string());
        out.push(SessionCommit {
            oid: oid_str.clone(),
            short_oid: oid_str.chars().take(7).collect(),
            summary,
            is_snapshot: false,
            lane_ref: None,
            color_index: None,
            author_timestamp: found.as_ref().map(|c| c.author().when().seconds()),
            exists: found.is_some(),
            picked: true,
        });
    }

    out
}

/// The review's commits as the panel reads them, in graph order.
///
/// Each is one someone added or one a thread was left on, marked by which it
/// is, and by whether it is one of the `snapshots` Trunk took of uncommitted
/// work.
#[must_use]
pub fn review_commits(
    picked: &[String],
    threaded: &[String],
    snapshots: &[String],
    graph: &trunk_git::types::GraphResult,
    repo: &git2::Repository,
) -> Vec<SessionCommit> {
    let all: Vec<String> = picked.iter().chain(threaded).cloned().collect();
    let mut out = intersect_graph_order(&all, graph, repo);
    for commit in &mut out {
        commit.picked = picked.contains(&commit.oid);
        commit.is_snapshot = snapshots.contains(&commit.oid);
    }

    out
}

#[cfg(test)]
mod tests;
