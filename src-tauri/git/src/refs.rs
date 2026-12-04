//! The refs a repository has, as its sidebar lists them: the local branches with what
//! they track, the remote-tracking branches, the tags and the stashes.

use git2::{BranchType, Repository};

use crate::error::TrunkError;
use crate::remote_tracking::{Remotes, is_remote_head_alias};

/// Where HEAD points: a branch, which may have no commit yet, or a bare commit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    #[default]
    Detached,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalBranch {
    pub name: String,
    pub is_head: bool,
    /// The remote-tracking branch it tracks, such as `origin/main`.
    pub upstream: Option<String>,
    /// The commit it points at, in hex, when it leads to one.
    pub tip: Option<String>,
    /// Commits on the branch and not on its upstream, and the other way round.
    pub ahead: usize,
    pub behind: usize,
    pub last_commit_timestamp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteTrackingBranch {
    /// The branch's short name, such as `origin/main`.
    pub name: String,
    /// The remote it belongs to, which may itself hold a "/". None when no remote's
    /// fetch refspec writes it, or more than one does.
    pub remote: Option<String>,
    pub tip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// The tag's full ref name, such as `refs/tags/v1`.
    pub name: String,
    pub short_name: String,
    /// The commit it peels to, when it peels to one.
    pub tip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stash {
    pub index: usize,
    pub message: String,
    pub oid: String,
    /// The commit the stash was made on.
    pub parent_oid: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refs {
    pub head: Head,
    pub local: Vec<LocalBranch>,
    pub remote: Vec<RemoteTrackingBranch>,
    pub tags: Vec<Tag>,
    pub stashes: Vec<Stash>,
}

/// Every ref `repo` has. A branch that will not read is left out, and one whose
/// upstream or tip will not read is listed without it.
///
/// # Errors
///
/// Returns the git error when HEAD will not read, or the branches, tags or stashes
/// will not enumerate.
pub fn list(repo: &mut Repository) -> Result<Refs, TrunkError> {
    let head = head(repo)?;
    let local = local_branches(repo, &head)?;
    let remote = remote_tracking_branches(repo)?;
    let tags = tags(repo)?;
    let stashes = stashes(repo)?;

    Ok(Refs {
        head,
        local,
        remote,
        tags,
        stashes,
    })
}

/// HEAD's branch, read from its symbolic target so that a branch with no commit yet,
/// as in a new repository, still counts as checked out.
fn head(repo: &Repository) -> Result<Head, TrunkError> {
    let reference = repo.find_reference("HEAD")?;
    let branch = reference
        .symbolic_target_bytes()
        .and_then(|target| target.strip_prefix(b"refs/heads/"));

    Ok(branch.map_or(Head::Detached, |name| {
        Head::Branch(String::from_utf8_lossy(name).into_owned())
    }))
}

fn local_branches(repo: &Repository, head: &Head) -> Result<Vec<LocalBranch>, TrunkError> {
    let branches = repo
        .branches(Some(BranchType::Local))?
        .filter_map(Result::ok)
        .map(|(branch, _)| {
            let name = branch.name().ok().flatten().unwrap_or("").to_owned();
            let upstream = branch.upstream().ok();
            let tip = branch.get().peel_to_commit().ok();
            let (ahead, behind) = match (&upstream, &tip) {
                (Some(upstream), Some(tip)) => upstream.get().target().map_or((0, 0), |theirs| {
                    repo.graph_ahead_behind(tip.id(), theirs).unwrap_or((0, 0))
                }),
                _ => (0, 0),
            };

            LocalBranch {
                is_head: *head == Head::Branch(name.clone()),
                name,
                upstream: upstream
                    .and_then(|upstream| upstream.name().ok().flatten().map(str::to_owned)),
                tip: tip.as_ref().map(|tip| tip.id().to_string()),
                ahead,
                behind,
                last_commit_timestamp: tip.map_or(0, |tip| tip.author().when().seconds()),
            }
        })
        .collect();

    Ok(branches)
}

/// Every remote-tracking branch but a remote's HEAD, and but a symbolic ref that
/// leads nowhere, named with its remote.
fn remote_tracking_branches(repo: &Repository) -> Result<Vec<RemoteTrackingBranch>, TrunkError> {
    let remotes = Remotes::read(repo);
    let branches = repo
        .branches(Some(BranchType::Remote))?
        .filter_map(Result::ok)
        .filter_map(|(branch, _)| {
            let reference = branch.get();
            let tip = reference.peel_to_commit().ok();
            if reference.symbolic_target_bytes().is_some()
                && (is_remote_head_alias(reference, || &remotes) || tip.is_none())
            {
                return None;
            }
            let name = branch.name().ok().flatten()?.to_owned();

            Some(RemoteTrackingBranch {
                name,
                remote: reference
                    .name()
                    .ok()
                    .and_then(|refname| remotes.name_of(refname)),
                tip: tip.map(|tip| tip.id().to_string()),
            })
        })
        .collect();

    Ok(branches)
}

/// Every tag, including one that names a tree or a blob, which has no commit to open.
fn tags(repo: &Repository) -> Result<Vec<Tag>, TrunkError> {
    let mut found = Vec::new();
    repo.tag_foreach(|oid, name| {
        found.push((oid, std::str::from_utf8(name).unwrap_or("").to_owned()));
        true
    })?;

    let tags = found
        .into_iter()
        .map(|(oid, name)| Tag {
            short_name: name.strip_prefix("refs/tags/").unwrap_or(&name).to_owned(),
            tip: repo
                .find_object(oid, None)
                .and_then(|object| object.peel_to_commit())
                .ok()
                .map(|commit| commit.id().to_string()),
            name,
        })
        .collect();

    Ok(tags)
}

/// Every stash, newest first. Reading them needs `repo` mutably, so the commit each
/// was made on is looked up once the walk is over.
fn stashes(repo: &mut Repository) -> Result<Vec<Stash>, TrunkError> {
    let mut found = Vec::new();
    repo.stash_foreach(|index, message, oid| {
        found.push((index, message.to_owned(), *oid));
        true
    })?;

    let stashes = found
        .into_iter()
        .map(|(index, message, oid)| Stash {
            index,
            message,
            oid: oid.to_string(),
            parent_oid: repo
                .find_commit(oid)
                .and_then(|commit| commit.parent_id(0))
                .ok()
                .map(|parent| parent.to_string()),
        })
        .collect();

    Ok(stashes)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use git2::{BranchType, Oid, Repository, Signature, StashFlags};
    use tempfile::TempDir;

    use super::{Head, LocalBranch, RemoteTrackingBranch, Stash, Tag, list};

    const COMMITTED_AT: i64 = 1_700_000_000;

    fn signature() -> Signature<'static> {
        Signature::new(
            "Fixture",
            "fixture@example.invalid",
            &git2::Time::new(COMMITTED_AT, 0),
        )
        .unwrap()
    }

    fn commit_file(repo: &Repository, name: &str, contents: &str) -> Oid {
        std::fs::write(repo.workdir().unwrap().join(name), contents).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new(name)).unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

        repo.commit(
            Some("HEAD"),
            &signature(),
            &signature(),
            name,
            &tree,
            &parents,
        )
        .unwrap()
    }

    fn tag_annotated(repo: &Repository, name: &str, commit: Oid) {
        let target = repo.find_object(commit, None).unwrap();
        repo.tag(name, &target, &signature(), "annotated", false)
            .unwrap();
    }

    fn tag_tree_of(repo: &Repository, name: &str, commit: Oid) {
        let tree = repo.find_commit(commit).unwrap().tree().unwrap();
        repo.tag_lightweight(name, tree.as_object(), false).unwrap();
    }

    fn fixture() -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        let repo = Repository::init(dir.path()).unwrap();
        repo.set_head("refs/heads/main").unwrap();

        (dir, repo)
    }

    #[test]
    fn lists_local_branches_with_the_checked_out_one_marked() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        repo.branch("feature", &repo.find_commit(tip).unwrap(), false)
            .unwrap();

        let refs = list(&mut repo).unwrap();

        let branch = |name: &str, is_head| LocalBranch {
            name: name.to_owned(),
            is_head,
            upstream: None,
            tip: Some(tip.to_string()),
            ahead: 0,
            behind: 0,
            last_commit_timestamp: COMMITTED_AT,
        };
        assert_eq!(refs.local, [branch("feature", false), branch("main", true)]);
    }

    #[test]
    fn a_new_repositorys_head_is_its_branch_with_no_commit_yet() {
        let (_dir, mut repo) = fixture();

        let refs = list(&mut repo).unwrap();

        assert_eq!(refs.head, Head::Branch("main".to_owned()));
    }

    #[test]
    fn a_head_on_a_bare_commit_is_detached() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        repo.set_head_detached(tip).unwrap();

        let refs = list(&mut repo).unwrap();

        assert_eq!(refs.head, Head::Detached);
    }

    #[test]
    fn a_branch_names_its_upstream_and_counts_the_commits_it_is_ahead_and_behind() {
        let (_dir, mut repo) = fixture();
        let base = commit_file(&repo, "a", "1");
        repo.remote("origin", "https://example.invalid/repo.git")
            .unwrap();
        repo.reference("refs/remotes/origin/main", base, false, "fixture")
            .unwrap();
        repo.find_branch("main", BranchType::Local)
            .unwrap()
            .set_upstream(Some("origin/main"))
            .unwrap();
        commit_file(&repo, "b", "2");
        commit_file(&repo, "c", "3");

        let refs = list(&mut repo).unwrap();

        let main = &refs.local[0];
        assert_eq!(
            (main.upstream.as_deref(), main.ahead, main.behind),
            (Some("origin/main"), 2, 0)
        );
    }

    #[test]
    fn lists_remote_tracking_branches_under_their_remote_without_its_head_alias() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        repo.remote("origin", "https://example.invalid/repo.git")
            .unwrap();
        repo.reference("refs/remotes/origin/main", tip, false, "fixture")
            .unwrap();
        repo.reference_symbolic(
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
            false,
            "fixture",
        )
        .unwrap();

        let refs = list(&mut repo).unwrap();

        assert_eq!(
            refs.remote,
            [RemoteTrackingBranch {
                name: "origin/main".to_owned(),
                remote: Some("origin".to_owned()),
                tip: Some(tip.to_string()),
            }]
        );
    }

    #[test]
    fn lists_tags_at_the_commit_they_peel_to() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        tag_annotated(&repo, "v1", tip);

        let refs = list(&mut repo).unwrap();

        assert_eq!(
            refs.tags,
            [Tag {
                name: "refs/tags/v1".to_owned(),
                short_name: "v1".to_owned(),
                tip: Some(tip.to_string()),
            }]
        );
    }

    #[test]
    fn lists_a_tag_of_a_tree_with_no_commit_to_open() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        tag_tree_of(&repo, "tree", tip);

        let refs = list(&mut repo).unwrap();

        assert_eq!(refs.tags[0].tip, None);
    }

    #[test]
    fn lists_stashes_newest_first_with_the_commit_each_was_made_on() {
        let (_dir, mut repo) = fixture();
        let base = commit_file(&repo, "a", "1");
        std::fs::write(repo.workdir().unwrap().join("a"), "2").unwrap();
        let older = repo
            .stash_save(&signature(), "older", Some(StashFlags::DEFAULT))
            .unwrap();
        std::fs::write(repo.workdir().unwrap().join("a"), "3").unwrap();
        let newer = repo
            .stash_save(&signature(), "newer", Some(StashFlags::DEFAULT))
            .unwrap();

        let refs = list(&mut repo).unwrap();

        let stash = |index, message: &str, oid: Oid| Stash {
            index,
            message: message.to_owned(),
            oid: oid.to_string(),
            parent_oid: Some(base.to_string()),
        };
        assert_eq!(
            refs.stashes,
            [
                stash(0, "On main: newer", newer),
                stash(1, "On main: older", older),
            ]
        );
    }
}
