use std::collections::HashSet;

use trunk_git::commit::summary;
use trunk_git::error::{Code, TrunkError};

use super::action::RebaseTodoAction;
use super::source::stale_todo;

/// The rebase range, newest first: every commit reachable from `source` and not from
/// `base`, or every commit reachable from `source` when `base` is `None`.
///
/// A todo of picks cannot replay a merge, so a range holding one is refused with
/// `rebase_has_merge`, naming the oldest merge and counting the others.
pub(super) fn replayable_range(
    repo: &git2::Repository,
    source: git2::Oid,
    base: Option<git2::Oid>,
) -> Result<Vec<git2::Commit<'_>>, TrunkError> {
    let mut revwalk = repo.revwalk()?;
    revwalk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)?;
    revwalk.push(source)?;
    if let Some(base) = base {
        revwalk.hide(base)?;
    }

    let mut commits = Vec::new();
    let mut merges = Vec::new();
    for oid in revwalk {
        let commit = repo.find_commit(oid?)?;
        if commit.parent_count() > 1 {
            merges.push(commit.clone());
        }
        commits.push(commit);
    }

    match merges.split_last() {
        Some((oldest, newer)) => Err(merge_refusal(oldest, newer.len())),
        None => Ok(commits),
    }
}

fn merge_refusal(merge: &git2::Commit<'_>, others: usize) -> TrunkError {
    let oid = merge.id().to_string();
    let summary = summary(merge);
    let more = if others > 0 {
        format!(", and {others} more")
    } else {
        String::new()
    };

    TrunkError::new(
        Code::RebaseHasMerge,
        format!(
            "Interactive rebase can't replay merge commits. {} {summary} is a merge in this range{more}.",
            &oid[..7]
        ),
    )
}

/// Refuses a range holding a merge, and a todo that is not the rebase range: every commit
/// in it exactly once, drops included, and nothing else. Git replays whatever the todo
/// names, so a commit that landed after the listing was built would be dropped without a
/// word, and a commit named twice or from outside the range would stop the rebase partway.
pub(super) fn ensure_todo_lists_the_range(
    repo: &git2::Repository,
    source: git2::Oid,
    base_oid: Option<&str>,
    todo_items: &[RebaseTodoAction],
) -> Result<(), TrunkError> {
    let base = base_oid
        .map(git2::Oid::from_str)
        .transpose()
        .map_err(|e| TrunkError::new(Code::InvalidOid, e.to_string()))?;
    let range: HashSet<String> = replayable_range(repo, source, base)?
        .iter()
        .map(|commit| commit.id().to_string())
        .collect();

    let mut listed: HashSet<&str> = HashSet::new();
    let lists_each_once = todo_items
        .iter()
        .all(|item| range.contains(&item.oid) && listed.insert(&item.oid));

    if lists_each_once && listed.len() == range.len() {
        Ok(())
    } else {
        Err(stale_todo())
    }
}
