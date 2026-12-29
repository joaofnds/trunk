use git2::{Oid, Repository, Sort};

use crate::commit_id::CommitId;
use crate::graph::{WalkedCommit, walk_order, walk_tips};
use crate::head;

pub(super) fn libgit2_order(repo: &Repository, stashes: &[Oid]) -> Vec<Oid> {
    let mut revwalk = repo.revwalk().unwrap();
    revwalk.push_glob("refs/heads").unwrap();
    revwalk.push_glob("refs/remotes").unwrap();
    revwalk.push_glob("refs/tags").unwrap();
    if let Some(head) = head_tip(repo) {
        revwalk.push(head).unwrap();
    }
    for &stash in stashes {
        revwalk.push(stash).unwrap();
    }
    revwalk.set_sorting(Sort::TIME | Sort::TOPOLOGICAL).unwrap();

    revwalk.collect::<Result<Vec<_>, _>>().unwrap()
}

pub(super) fn ported_order(repo: &Repository, stashes: &[Oid]) -> Vec<Oid> {
    let tips = walk_tips(repo, head_tip(repo), stashes).unwrap();
    walk_order(&tips, |oid| {
        let commit = WalkedCommit::read(repo, oid)?;
        Ok((commit.parents.clone(), commit.committer_time))
    })
    .unwrap()
}

fn head_tip(repo: &Repository) -> Option<Oid> {
    head::commit_id(repo).unwrap().map(CommitId::oid)
}
