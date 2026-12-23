use std::cell::OnceCell;
use ts_rs::TS;

use serde::{Deserialize, Serialize};
use tauri::State;
use trunk_git::commit::{Signature, summary};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_tracking::{Remotes, is_remote_head_alias};

use super::on_repository;
use super::range::replayable_range;
use super::source::{RebaseSource, read_rebase_source};
use crate::state::{OpenRepos, RepoState};

#[derive(Debug, Serialize, Clone, TS)]
pub struct RebaseTodoItem {
    pub oid: String,
    pub short_oid: String,
    pub summary: String,
    pub author_name: String,
    pub author_timestamp: i64,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_rebase_todo(
    activity: crate::activity::Activity,
    path: String,
    target: RebasePreviewTarget,
    state: State<'_, RepoState>,
) -> Result<RebaseTodo, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        get_rebase_todo_inner(&path, &target, repos)
    })
    .await
}

/// The commits an interactive rebase from a commit or a branch's fork point would replay.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `fork_point_error` when the
/// branch shares no history with HEAD or does not resolve, `rebase_has_merge` when the
/// range holds a merge commit, and the git error when HEAD cannot be read or the walk
/// fails.
pub fn get_rebase_todo_inner(
    path: &str,
    target: &RebasePreviewTarget,
    state_map: &OpenRepos,
) -> Result<RebaseTodo, TrunkError> {
    let repo = state_map.open(path)?;
    let (source, source_oid) = read_rebase_source(&repo)?;

    let resolved_base = match target {
        RebasePreviewTarget::Commit { oid } => {
            let commit = repo.find_commit(oid.oid())?;
            if commit.parent_count() == 0 {
                None
            } else {
                Some(commit.parent_id(0)?)
            }
        }
        RebasePreviewTarget::Branch { ref_name } => Some(fork_point(&repo, ref_name, source_oid)?),
    };

    let items: Vec<RebaseTodoItem> = replayable_range(&repo, source_oid, resolved_base)?
        .iter()
        .rev()
        .map(|commit| {
            let id = CommitId::from(commit.id());
            RebaseTodoItem {
                short_oid: id.short(),
                oid: id.to_string(),
                summary: summary(commit),
                author_name: Signature::of(&commit.author()).name,
                author_timestamp: commit.time().seconds(),
            }
        })
        .collect();

    Ok(RebaseTodo {
        source,
        base_oid: resolved_base.map(|oid| oid.to_string()),
        base_branch: resolved_base
            .filter(|_| !items.is_empty())
            .and_then(|oid| branch_name_at(&repo, oid)),
        items,
    })
}

#[derive(Debug, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RebasePreviewTarget {
    Commit { oid: CommitId },
    Branch { ref_name: String },
}

/// The listing and the source and base it was built from.
///
/// `base_oid` is `None` when the clicked commit is the repository root, which rebases
/// from `--root`.
#[derive(Debug, Serialize, TS)]
pub struct RebaseTodo {
    pub source: RebaseSource,
    pub base_oid: Option<String>,
    /// The branch pointing to the resolved base, when there is a plan to show.
    pub base_branch: Option<String>,
    pub items: Vec<RebaseTodoItem>,
}

fn fork_point(
    repo: &git2::Repository,
    branch: &str,
    source: git2::Oid,
) -> Result<git2::Oid, TrunkError> {
    let failed = |e: git2::Error| TrunkError::new(Code::ForkPointError, e.message().to_owned());

    let theirs = repo
        .revparse_single(branch)
        .and_then(|object| object.peel_to_commit())
        .map_err(failed)?;
    match repo.merge_base(theirs.id(), source) {
        Err(e) if e.code() == git2::ErrorCode::NotFound => Err(TrunkError::new(
            Code::ForkPointError,
            format!("{branch} shares no history with the current branch"),
        )),
        result => result.map_err(failed),
    }
}

fn branch_name_at(repo: &git2::Repository, oid: git2::Oid) -> Option<String> {
    let remotes = OnceCell::new();
    let read_remotes =
        || remotes.get_or_init(|| optional_base_ref(Remotes::try_read(repo)).unwrap_or_default());

    [git2::BranchType::Local, git2::BranchType::Remote]
        .into_iter()
        .find_map(|kind| {
            optional_base_ref(repo.branches(Some(kind)))?
                .filter_map(optional_base_ref)
                .find_map(|(branch, _)| {
                    let name = optional_base_ref(branch.name())??;
                    let reference = branch.get();
                    if kind == git2::BranchType::Remote
                        && is_remote_head_alias(reference, read_remotes)
                    {
                        return None;
                    }

                    let target = reference
                        .target()
                        .or_else(|| optional_base_ref(reference.resolve())?.target());
                    (target == Some(oid)).then(|| name.to_owned())
                })
        })
}

fn optional_base_ref<T>(result: Result<T, git2::Error>) -> Option<T> {
    result
        .inspect_err(|error| eprintln!("Rebase base label lookup skipped: {error}"))
        .ok()
}
