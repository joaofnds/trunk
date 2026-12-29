use std::cell::OnceCell;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::range::replayable_range;
use super::source::{RebaseSource, read_rebase_source};
use crate::commit::{Signature, message, summary};
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::ref_name::RefName;
use crate::remote_tracking::{Remotes, is_remote_head_alias};

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct RebaseTodoItem {
    pub oid: CommitId,
    pub short_oid: String,
    pub summary: String,
    pub message: String,
    pub author_name: String,
    pub author_timestamp: i64,
}

#[derive(Debug, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RebasePreviewTarget {
    Commit { oid: CommitId },
    Branch { ref_name: RefName },
}

/// `base_oid` is `None` when the clicked commit is the repository root, which rebases
/// from `--root`.
#[derive(Debug, Serialize, TS)]
pub struct RebaseTodo {
    pub source: RebaseSource,
    pub base_oid: Option<CommitId>,
    pub base_branch: Option<String>,
    pub items: Vec<RebaseTodoItem>,
}

impl RebaseTodo {
    /// # Errors
    ///
    /// Returns `fork_point_error` when the branch shares no history with HEAD or does not
    /// resolve, `rebase_has_merge` when the range holds a merge commit, and the git error
    /// when HEAD cannot be read or the walk fails.
    pub fn read(repo: &git2::Repository, target: &RebasePreviewTarget) -> Result<Self, TrunkError> {
        let (source, source_oid) = read_rebase_source(repo)?;

        let resolved_base = match target {
            RebasePreviewTarget::Commit { oid } => {
                let commit = repo.find_commit(oid.oid())?;
                if commit.parent_count() == 0 {
                    None
                } else {
                    Some(commit.parent_id(0)?)
                }
            }
            RebasePreviewTarget::Branch { ref_name } => {
                Some(fork_point(repo, ref_name, source_oid)?)
            }
        };

        let items: Vec<RebaseTodoItem> = replayable_range(repo, source_oid, resolved_base)?
            .iter()
            .rev()
            .map(|commit| {
                let id = CommitId::from(commit.id());
                let author = Signature::of_author(commit);

                RebaseTodoItem {
                    short_oid: id.short(),
                    oid: id,
                    summary: summary(commit),
                    message: message(commit),
                    author_name: author.name,
                    author_timestamp: author.time,
                }
            })
            .collect();
        let base_branch = if items.is_empty() {
            None
        } else {
            resolved_base.and_then(|oid| branch_name_at(repo, oid))
        };

        Ok(Self {
            source,
            base_oid: resolved_base.map(CommitId::from),
            base_branch,
            items,
        })
    }
}

fn fork_point(
    repo: &git2::Repository,
    RefName(branch): &RefName,
    source: git2::Oid,
) -> Result<git2::Oid, TrunkError> {
    let failed =
        |error: git2::Error| TrunkError::new(Code::ForkPointError, error.message().to_owned());

    let theirs = repo
        .revparse_single(branch)
        .and_then(|object| object.peel_to_commit())
        .map_err(failed)?;

    match repo.merge_base(theirs.id(), source) {
        Err(error) if error.code() == git2::ErrorCode::NotFound => Err(TrunkError::new(
            Code::ForkPointError,
            format!("{branch} shares no history with the current branch"),
        )),
        result => result.map_err(failed),
    }
}

fn branch_name_at(repo: &git2::Repository, oid: git2::Oid) -> Option<String> {
    let remotes = OnceCell::new();
    let read_remotes =
        || remotes.get_or_init(|| optional_base_ref(Remotes::read(repo)).unwrap_or_default());

    for kind in [git2::BranchType::Local, git2::BranchType::Remote] {
        let Some(branches) = optional_base_ref(repo.branches(Some(kind))) else {
            continue;
        };

        for (branch, _) in branches.filter_map(optional_base_ref) {
            let reference = branch.get();
            let is_alias =
                kind == git2::BranchType::Remote && is_remote_head_alias(reference, read_remotes);
            if is_alias || target_of(reference) != Some(oid) {
                continue;
            }

            if let Some(Some(name)) = optional_base_ref(branch.name()) {
                return Some(name.to_owned());
            }
        }
    }

    None
}

fn target_of(reference: &git2::Reference<'_>) -> Option<git2::Oid> {
    reference
        .target()
        .or_else(|| optional_base_ref(reference.resolve())?.target())
}

fn optional_base_ref<T>(result: Result<T, git2::Error>) -> Option<T> {
    result
        .inspect_err(|error| eprintln!("Rebase base label lookup skipped: {error}"))
        .ok()
}
