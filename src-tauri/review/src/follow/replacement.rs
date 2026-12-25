use super::lines::first_parent_tree;
use git2::{Commit, Oid, Repository};
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::Arc;
use trunk_git::commit::{self, Signature};
use trunk_git::error::TrunkError;
use trunk_git::graph_input::CommitFacts;

/// The one captured commit that replaced `left`: the same author, the same
/// author time and the same subject. A reword changes the subject, so when no
/// commit matches all three, the one same-author, same-second commit whose
/// changes have `left`'s patch-id takes its place. Any other outcome is no
/// replacement, because a dropped commit's sibling authored in the same second
/// must never take its review.
pub(super) fn replacement<S: BuildHasher>(
    repo: &Repository,
    left: &Commit<'_>,
    captured: &HashMap<Oid, Arc<CommitFacts>, S>,
) -> Result<Option<Oid>, TrunkError> {
    let author = Signature::of_author(left);
    let subject = commit::summary(left);
    let same_second: Vec<(Oid, &CommitFacts)> = captured
        .iter()
        .filter(|(_, facts)| {
            facts.author_timestamp == author.time && facts.author_email == author.email
        })
        .map(|(oid, facts)| (*oid, &**facts))
        .collect();

    let same_subject: Vec<Oid> = same_second
        .iter()
        .filter(|(_, facts)| facts.summary == subject)
        .map(|(oid, _)| *oid)
        .collect();
    if !same_subject.is_empty() {
        return Ok(single(same_subject));
    }

    if same_second.is_empty() {
        return Ok(None);
    }

    let wanted = patch_id(repo, left)?;
    let mut same_changes = Vec::new();
    for (oid, _) in same_second {
        if patch_id(repo, &repo.find_commit(oid)?)? == wanted {
            same_changes.push(oid);
        }
    }

    Ok(single(same_changes))
}

fn single(oids: Vec<Oid>) -> Option<Oid> {
    match oids.as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

fn patch_id(repo: &Repository, commit: &Commit<'_>) -> Result<Oid, TrunkError> {
    let parent = first_parent_tree(commit)?;
    let diff = repo.diff_tree_to_tree(parent.as_ref(), Some(&commit.tree()?), None)?;

    Ok(diff.patchid(None)?)
}

#[cfg(test)]
mod tests;
